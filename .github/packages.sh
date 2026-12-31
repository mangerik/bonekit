#!/bin/sh
# Installs packages on a machine of GitHub with Ubuntu. The mirror beside it is quick, but now and then it gives only some
# kilobytes in a second and a job stands still for ten minutes: after a minute this goes on with the main one.
#   .github/packages.sh <package>...
for try in 1 2 3; do
	# shellcheck disable=SC2016
	sudo timeout 60 sh -c 'apt-get update -q && apt-get install -qy --download-only "$@"' sh "$@" && break
	echo "::notice title=Slow packages::Try $try did not end, going on with archive.ubuntu.com"
	sudo sed -i 's/azure\.archive\.ubuntu/archive.ubuntu/' /etc/apt/sources.list $(ls /etc/apt/sources.list.d/*.sources /etc/apt/apt-mirrors.txt 2>/dev/null)
done
sudo apt-get install -qy "$@"
