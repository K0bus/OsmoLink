package dev.osmolink.app

import android.Manifest
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothClass
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothSocket
import android.content.Context
import android.util.Log
import java.io.InputStream
import java.io.OutputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.util.UUID

/**
 * Transport Bluetooth de secours : quand aucun PC n'est joignable en Wi-Fi,
 * on ouvre un canal RFCOMM vers un ordinateur appairé et on le présente au
 * moteur comme une connexion TCP locale.
 */
class BluetoothLink(private val service: OsmoLinkService) {
    companion object {
        val UUID_SERVICE: UUID = UUID.fromString("7a4e1b2c-9d3f-4e8a-b5c6-0f1e2d3c4b5a")

        fun adapter(ctx: Context): BluetoothAdapter? = ctx.getSystemService(BluetoothManager::class.java)?.adapter

        @Suppress("MissingPermission")
        fun adapterName(ctx: Context): String? =
            if (Permissions.hasBluetooth(ctx)) runCatching { adapter(ctx)?.name }.getOrNull() else null
    }

    @Volatile private var running = false

    fun start() {
        running = true
        Thread({ loop() }, "bluetooth").start()
    }

    fun stop() {
        running = false
    }

    private fun loop() {
        Thread.sleep(15_000)
        while (running) {
            if (service.pc == null) tryConnect()
            Thread.sleep(30_000)
        }
    }

    @Suppress("MissingPermission")
    private fun tryConnect() {
        if (!Permissions.hasBluetooth(service)) return
        val adapter = adapter(service) ?: return
        if (!adapter.isEnabled) return
        val computers = adapter.bondedDevices.filter { it.bluetoothClass?.majorDeviceClass == BluetoothClass.Device.Major.COMPUTER }
        for (dev in computers) {
            if (service.pc != null) return
            val socket = try {
                dev.createRfcommSocketToServiceRecord(UUID_SERVICE).also { it.connect() }
            } catch (e: Exception) {
                continue
            }
            Log.i(OsmoLinkService.TAG, "Bluetooth : connecté à ${dev.name}")
            bridge(socket)
            return
        }
    }

    /**
     * Association demandée par le PC (audio des appels) : le PC s'est rendu
     * visible ; Android affiche le code à confirmer.
     */
    @Suppress("MissingPermission")
    fun bond(address: String) {
        fun result(ok: Boolean, error: String?) =
            service.send(Msg.of("bluetooth_bond_result", Msg.obj("ok" to ok, "error" to error)))
        if (!Permissions.hasBluetooth(service)) return result(false, "permission")
        val adapter = adapter(service) ?: return result(false, "no_bluetooth")
        if (!adapter.isEnabled) return result(false, "bluetooth_off")
        if (!android.bluetooth.BluetoothAdapter.checkBluetoothAddress(address)) return result(false, "address")
        val dev = adapter.getRemoteDevice(address)
        if (dev.bondState == android.bluetooth.BluetoothDevice.BOND_BONDED) return result(true, null)
        val receiver = object : android.content.BroadcastReceiver() {
            override fun onReceive(context: Context, intent: android.content.Intent) {
                @Suppress("DEPRECATION")
                val d: android.bluetooth.BluetoothDevice? = intent.getParcelableExtra(android.bluetooth.BluetoothDevice.EXTRA_DEVICE)
                if (d?.address != address) return
                when (intent.getIntExtra(android.bluetooth.BluetoothDevice.EXTRA_BOND_STATE, -1)) {
                    android.bluetooth.BluetoothDevice.BOND_BONDED -> { result(true, null); runCatching { service.unregisterReceiver(this) } }
                    android.bluetooth.BluetoothDevice.BOND_NONE -> { result(false, "refused"); runCatching { service.unregisterReceiver(this) } }
                }
            }
        }
        service.registerReceiver(receiver, android.content.IntentFilter(android.bluetooth.BluetoothDevice.ACTION_BOND_STATE_CHANGED))
        if (!dev.createBond()) {
            runCatching { service.unregisterReceiver(receiver) }
            result(false, "refused")
        }
    }

    /** Relie la socket RFCOMM à une socket TCP locale que le moteur ouvre. */
    private fun bridge(bt: BluetoothSocket) {
        val server = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))
        Thread({
            try {
                val tcp = server.accept()
                server.close()
                tcp.tcpNoDelay = true
                pipe(tcp.getInputStream(), bt.outputStream) { runCatching { bt.close() }; runCatching { tcp.close() } }
                pipe(bt.inputStream, tcp.getOutputStream()) { runCatching { bt.close() }; runCatching { tcp.close() } }
            } catch (e: Exception) {
                runCatching { bt.close() }
            }
        }, "bt-accept").start()
        try {
            Native.call("connect_address", Msg.obj("address" to "127.0.0.1:${server.localPort}"))
        } catch (e: Exception) {
            Log.d(OsmoLinkService.TAG, "Bluetooth : ${e.message}")
            runCatching { bt.close() }
            runCatching { server.close() }
        }
    }

    private fun pipe(input: InputStream, output: OutputStream, onEnd: () -> Unit) {
        Thread({
            val buf = ByteArray(16 * 1024)
            try {
                while (true) {
                    val n = input.read(buf)
                    if (n < 0) break
                    output.write(buf, 0, n)
                    output.flush()
                }
            } catch (_: Exception) {
            } finally {
                onEnd()
            }
        }, "bt-pipe").start()
    }
}
