{
  runCommand,
  binutils,
  dpkg,
  edgepad,
  version,
}:

runCommand "edgepad-${version}-release"
  {
    nativeBuildInputs = [
      binutils
      dpkg
    ];
  }
  ''
    mkdir -p "$out"
    cp ${edgepad}/bin/edgepad "$out/edgepad-x86_64-unknown-linux-musl"
    if readelf -l "$out/edgepad-x86_64-unknown-linux-musl" | grep -q INTERP; then
      echo "release binary unexpectedly requires a dynamic loader" >&2
      exit 1
    fi
    test "$("$out/edgepad-x86_64-unknown-linux-musl" --version)" = "edgepad ${version}"
    cp ${../packaging/70-edgepad.rules} "$out/70-edgepad.rules"
    cp ${../packaging/edgepad.service} "$out/edgepad.service"
    cp ${../packaging/edgepad.toml} "$out/edgepad.toml"
    cp ${../examples/edgepad.toml.example} "$out/edgepad.toml.example"

    deb=edgepad_${version}_amd64.deb
    mkdir -p pkg/DEBIAN pkg/usr/lib/modules-load.d
    substitute ${../packaging/debian/control} pkg/DEBIAN/control \
      --replace-fail '@version@' '${version}'
    for script in postinst prerm postrm; do
      install -m755 ${../packaging/debian}/"$script" pkg/DEBIAN/
    done
    install -Dm755 "$out/edgepad-x86_64-unknown-linux-musl" pkg/usr/bin/edgepad
    install -Dm644 "$out/edgepad.toml" pkg/usr/share/edgepad/edgepad.toml
    install -Dm644 "$out/70-edgepad.rules" pkg/usr/lib/udev/rules.d/70-edgepad.rules
    echo uinput > pkg/usr/lib/modules-load.d/edgepad.conf
    install -Dm644 ${../packaging/debian/edgepad.service} pkg/usr/lib/systemd/user/edgepad.service
    install -Dm644 "$out/edgepad.toml.example" pkg/usr/share/doc/edgepad/examples/edgepad.toml
    install -m644 ${../LICENSE-MIT} pkg/usr/share/doc/edgepad/copyright
    install -m644 ${../LICENSE-APACHE} pkg/usr/share/doc/edgepad/LICENSE-APACHE
    echo "Installed-Size: $(du -sk --apparent-size pkg/usr | cut -f1)" >> pkg/DEBIAN/control
    (cd pkg && find usr -type f -print0 | sort -z | xargs -0 md5sum > DEBIAN/md5sums)
    dpkg-deb --root-owner-group -Zxz --build pkg "$out/$deb"

    test "$(dpkg-deb -f "$out/$deb" Version)" = '${version}'
    test "$(dpkg-deb -f "$out/$deb" Architecture)" = amd64
    dpkg-deb --raw-extract "$out/$deb" unpacked
    for script in postinst prerm postrm; do
      test -x "unpacked/DEBIAN/$script"
      sh -n "unpacked/DEBIAN/$script"
    done
    (cd unpacked && md5sum -c DEBIAN/md5sums)
    unpacked/usr/bin/edgepad doctor --config-only --config unpacked/usr/share/edgepad/edgepad.toml

    cd "$out"
    # install.sh verifies every entry in this manifest after downloading just these files.
    sha256sum edgepad-x86_64-unknown-linux-musl 70-edgepad.rules edgepad.service edgepad.toml edgepad.toml.example > checksums
    sha256sum "$deb" > "$deb.sha256"
  ''
