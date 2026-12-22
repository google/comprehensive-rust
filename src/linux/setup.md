---
minutes: 30
---

<!--
Copyright 2026 Google LLC
SPDX-License-Identifier: CC-BY-4.0
-->

# Setup & Virtual Machine Environment

Developing kernel code in Rust requires a Linux kernel build environment configured with Rust support (`CONFIG_RUST=y`).

Because your host operating system's kernel version does not match our custom development kernel tree, we do not run `insmod` directly on the host machine. Instead, we test our code inside a **QEMU virtual machine** running a minimal Debian root filesystem (`debian.img`), with our host working directory shared into the VM via 9p.

## 0. Host Prerequisites

You need a Linux x86-64 host with KVM enabled (`/dev/kvm` must be accessible to
your user). On Debian/Ubuntu, install the build and VM dependencies:

<!-- mdbook-xgettext: skip -->

```bash
sudo apt install build-essential flex bison bc libelf-dev libssl-dev cpio python3 qemu-system-x86 debootstrap curl git
```

## 1. Downloading & Setting Up the Toolchain

Create a dedicated workspace directory (`~/learn-rust`) and download the prebuilt, kernel-tested LLVM and Rust toolchain tarball from `kernel.org`:

<!-- mdbook-xgettext: skip -->

```bash
mkdir -p ~/learn-rust && cd ~/learn-rust

# Download and extract the prebuilt LLVM + Rust toolchain (one-time):
curl -O https://mirrors.edge.kernel.org/pub/tools/llvm/rust/files/llvm-23.1.6-rust-1.100.0-x86_64.tar.xz
echo "e9a19b6527db9fba0d5ba1382b09bcc7eb936db59adfa546f14fe77b5aa6eb87  llvm-23.1.6-rust-1.100.0-x86_64.tar.xz" | sha256sum -c
tar xvf llvm-23.1.6-rust-1.100.0-x86_64.tar.xz
```

Save the environment exports in `~/learn-rust/env.sh` so you can easily load them in every new terminal (or source `~/learn-rust/env.sh` from your `~/.bashrc`):

<!-- mdbook-xgettext: skip -->

```bash
cat <<'EOF' > ~/learn-rust/env.sh
llvm_prefix=$(realpath ~/learn-rust/llvm-23.1.6-rust-1.100.0-x86_64)
export PATH="$llvm_prefix/bin:$PATH"
export LIBCLANG_PATH="$llvm_prefix/lib/libclang.so"
EOF

# Run in every terminal where you build the kernel:
source ~/learn-rust/env.sh

# Install bindgen-cli into the toolchain directory (one-time):
cargo install --force --locked --root "$llvm_prefix" bindgen-cli --version 0.72.1
```

## 2. Workspace Setup & Minimal Debian VM Image

Clone your Linux kernel source tree into `~/learn-rust/linux` so your kernel git tree remains clean of test images and scripts:

<!-- mdbook-xgettext: skip -->

```bash
cd ~/learn-rust

# Clone the development kernel branch for the course:
git clone --branch rfl-course-edu https://github.com/Darksonn/linux.git

# If you already cloned the repository earlier, update to the latest rebased branch:
cd ~/learn-rust/linux && git fetch origin && git reset --hard origin/rfl-course-edu
```

To build a reusable Debian Bookworm disk image with `build-essential` (`gcc`, `make`) pre-installed and automatic 9p workspace mounting, save the following script as `create-image.sh` in your workspace directory (`~/learn-rust`) and run it:

<!-- mdbook-xgettext: skip -->

```bash
#!/usr/bin/env bash
# create-image.sh - Creates a minimal Debian disk image for QEMU kernel testing
set -euo pipefail

IMG="debian.img"
DIR="/tmp/debian-mount-$$"
DISTRO="bookworm"

echo "Creating 2GB ext4 disk image: $IMG"
dd if=/dev/zero of="$IMG" bs=1M seek=2047 count=1
mkfs.ext4 -F "$IMG"

echo "Mounting $IMG at $DIR..."
mkdir -p "$DIR"
mount -o loop "$IMG" "$DIR"

echo "Installing minimal Debian ($DISTRO) with debootstrap..."
debootstrap --arch=amd64 \
    --include=build-essential,kmod,udev,procps,strace,gdb,libboost-regex1.74.0,vim,nano,pciutils \
    "$DISTRO" "$DIR" http://deb.debian.org/debian/

echo "Configuring hostname, fstab, and serial console autologin..."
echo "debian-vm" > "$DIR/etc/hostname"
mkdir -p "$DIR/mnt"
cat <<EOF > "$DIR/etc/fstab"
/dev/root / ext4 defaults 0 0
hostshare /mnt 9p trans=virtio,version=9p2000.L,defaults 0 0
EOF
# Configure eth0 for DHCP (requires net.ifnames=0 in QEMU boot args)
echo -e "\nauto eth0\niface eth0 inet dhcp" >> "$DIR/etc/network/interfaces"


# Allow passwordless root login on the serial console (ttyS0)
sed -i 's/^root:[^:]*:/root::/' "$DIR/etc/shadow"
mkdir -p "$DIR/etc/systemd/system/serial-getty@ttyS0.service.d"
cat <<EOF > "$DIR/etc/systemd/system/serial-getty@ttyS0.service.d/autologin.conf"
[Service]
ExecStart=
ExecStart=-/sbin/agetty --autologin root -o '-p -- \\u' --keep-baud 115200,38400,9600 %I \$TERM
EOF

echo "Unmounting image..."
umount "$DIR"
rmdir "$DIR"

if [ -n "${SUDO_USER:-}" ]; then
    chown "$SUDO_USER" "$IMG"
fi

echo "Success! Created $IMG ready for QEMU."
```

<!-- mdbook-xgettext: skip -->

```bash
chmod +x create-image.sh
sudo ./create-image.sh
```

## 3. Configuring & Building the Kernel

Navigate into your `linux/` directory, verify toolchain support, and configure your kernel source tree with QEMU guest support (`kvm_guest.config`), Rust, DRM, sample modules, 9p filesystem sharing, and ACPI poweroff support:

<!-- mdbook-xgettext: skip -->

```bash
cd ~/learn-rust/linux

# Verify that the kernel build system recognizes the Rust toolchain:
make LLVM=1 rustavailable

# Start with standard x86-64 defaults optimized for QEMU VMs:
make LLVM=1 x86_64_defconfig
make LLVM=1 kvm_guest.config

# Keep module vermagic stable across local edits:
./scripts/config --disable CONFIG_LOCALVERSION_AUTO

# Enable Rust for Linux, DRM, and the course sample drivers:
./scripts/config --enable CONFIG_RUST
./scripts/config --enable CONFIG_DRM
./scripts/config --enable CONFIG_SAMPLES
./scripts/config --enable CONFIG_SAMPLES_RUST
./scripts/config --module SAMPLE_RUST_MINIMAL
./scripts/config --module SAMPLE_RUST_MISC_DEVICE
./scripts/config --module SAMPLE_RUST_MESSAGE_BOARD
./scripts/config --module SAMPLE_RUST_DRIVER_PCI_EDU_DRM

# Enable 9p filesystem support (required for sharing hostshare via /mnt):
./scripts/config --enable CONFIG_NET_9P
./scripts/config --enable CONFIG_NET_9P_VIRTIO
./scripts/config --enable CONFIG_9P_FS
./scripts/config --enable CONFIG_9P_FS_POSIX_ACL
./scripts/config --enable CONFIG_9P_FS_SECURITY

# Ensure ACPI poweroff and serial console are enabled:
./scripts/config --enable CONFIG_ACPI
./scripts/config --enable CONFIG_SERIAL_8250
./scripts/config --enable CONFIG_SERIAL_8250_CONSOLE

# Resolve remaining dependent options to defaults:
make LLVM=1 olddefconfig
```

Once configured, build the kernel and sample modules:

<!-- mdbook-xgettext: skip -->

```bash
make LLVM=1 -j$(nproc)
```

## 4. Booting QEMU with Workspace Sharing

Return to your parent workspace directory (`~/learn-rust`) and boot QEMU with `-machine q35,acpi=on`, `-device edu`, `-no-reboot`, and `acpi=force`:

<!-- mdbook-xgettext: skip -->

```bash
cd ~/learn-rust
qemu-system-x86_64 \
    -enable-kvm \
    -machine q35,acpi=on \
    -kernel linux/arch/x86/boot/bzImage \
    -drive file=debian.img,format=raw,if=virtio \
    -append "root=/dev/vda console=ttyS0 acpi=force net.ifnames=0" \
    -nographic \
    -no-reboot \
    -m 2G -smp 2 \
    -virtfs local,path=$PWD,mount_tag=hostshare,security_model=none,id=hostshare \
    -device edu
```

> **Note:** If you get a `Permission denied` error on `/dev/kvm`, either add your user to the `kvm` group (`sudo usermod -aG kvm "$USER"`, then start a new login shell or run `newgrp kvm`) or run `qemu-system-x86_64` with `sudo`.

## 5. Testing Inside the Virtual Machine

Once booted, QEMU automatically logs you into a `root@debian-vm:~#` prompt on the serial console. Your host workspace is automatically mounted at `/mnt` via `/etc/fstab`:

<!-- mdbook-xgettext: skip -->

```bash
# Enter the shared workspace (mounted automatically at /mnt):
cd /mnt/linux

# Verify custom kernel version:
uname -r

# Load the sample minimal driver and unload it:
insmod samples/rust/rust_minimal.ko
rmmod rust_minimal

# Exit the virtual machine
poweroff
```

<details>

- **Workspace Layout:** Keeping `debian.img`, `create-image.sh`, and C test programs in the parent directory (`~/learn-rust`) ensures that `git status` inside `linux/` remains clean.
- **First Build Timing:** The initial toolchain download, `debootstrap`, and cold kernel build can take 20–45 minutes depending on laptop speed and network. Subsequent module-only rebuilds (`make LLVM=1 samples/rust/...ko`) take only a few seconds. If a student did not clone in advance and is on slow classroom Wi-Fi, `git clone --depth=1 --branch rfl-course-edu ...` can save time, though a full clone is preferred when done ahead of time.
- **Why disable `CONFIG_LOCALVERSION_AUTO`?** Without it, editing a file marks the tree `-dirty` and changes the module vermagic, which would require rebuilding `bzImage` and rebooting QEMU before `insmod` accepts the new `.ko`.
- **Why `q35,acpi=on` and `acpi=force`?** Passing these ACPI flags to QEMU and the kernel boot command line ensures that `poweroff` triggers ACPI sleep state S5 (`reboot: Power down`), cleanly exiting QEMU without hanging. If QEMU ever hangs, press <kbd>Ctrl</kbd> + <kbd>A</kbd> then <kbd>X</kbd> to terminate it.
- **Automatic `/mnt` Mounting:** Because `/etc/fstab` maps `hostshare` to `/mnt`, both `/mnt/linux` and userspace test binaries in `/mnt/` are immediately accessible upon login.

</details>
