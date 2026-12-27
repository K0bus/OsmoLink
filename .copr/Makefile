# COPR (type « make_srpm ») : fabrique le SRPM de packaging/rpm/osmolink.spec.
# Cette étape a accès au réseau : spectool y télécharge l'archive de la version
# et SHA256SUMS.txt depuis GitHub. La compilation, elle, n'en a pas besoin.
spec := packaging/rpm/osmolink.spec

srpm:
	dnf -y install rpmdevtools rpm-build
	spectool -g -C $(outdir) $(spec)
	rpmbuild -bs --define "_sourcedir $(outdir)" --define "_srcrpmdir $(outdir)" $(spec)
