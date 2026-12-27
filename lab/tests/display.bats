#!/usr/bin/env bats
# SPEC-0005 AC-5 and AC-6: the virtual display and keyboard, through QMP.

setup_file() {
    load helper
    export VM="t-disp-$$"
    kailos-lab new --name "$VM" >/dev/null
}

teardown_file() {
    load helper
    remove_vm "$VM"
}

setup() {
    load helper
}

# AC-6 method: the guest has no password to type at a login prompt, so the test
# sets up an autologin getty on tty2 over SSH (setup only), then does everything
# the AC measures through the virtual keyboard: switch to tty2 with ctrl-alt-f2,
# type a command, press Enter. The file only exists if the guest received the keys.
# verifies: SPEC-0005/AC-6
@test "keys typed at the console create a file in the guest" {
    kailos-lab exec "$VM" -- sudo sh -c '
        mkdir -p /etc/systemd/system/getty@tty2.service.d
        printf "[Service]\nExecStart=\nExecStart=-/sbin/agetty --autologin lab --noclear %%I \$TERM\n" \
            >/etc/systemd/system/getty@tty2.service.d/autologin.conf
        systemctl daemon-reload
        systemctl restart getty@tty2.service'
    retry 30 kailos-lab exec "$VM" -- sh -c 'pgrep -t tty2 bash'
    kailos-lab key "$VM" ctrl-alt-f2
    sleep 2
    kailos-lab type "$VM" 'touch /tmp/typed-by-keys'
    kailos-lab key "$VM" ret
    retry 20 kailos-lab exec "$VM" -- test -f /tmp/typed-by-keys
}

# verifies: SPEC-0005/AC-5
@test "a screenshot works with the guest network down" {
    kailos-lab shot "$VM" >/dev/null
    # Down every interface a second after SSH returned, then prove the guest is cut off.
    kailos-lab exec "$VM" -- sudo sh -c '
        nohup sh -c "sleep 1; for i in \$(ls /sys/class/net); do [ \$i = lo ] || ip link set \$i down; done" \
            >/dev/null 2>&1 &'
    sleep 5
    run timeout 20 kailos-lab exec "$VM" -- true
    [ "$status" -ne 0 ]
    run kailos-lab --json shot "$VM"
    [ "$status" -eq 0 ]
    is_png "$(container_path "$(jq -r .data.path <<<"$output")")"
}
