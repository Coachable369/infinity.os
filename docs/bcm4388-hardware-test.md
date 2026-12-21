# BCM4388 hardware test

The ARM test build targets a Bluetooth PCI function with ID `14e4:5f72` and class `0280`. The platform must boot InfinityOS, retain EFI PCI I/O services, and support coherent PCI common buffers in the radio’s 32-bit address window. The Bluetooth driver polls its completion rings. OS support for booting a particular computer is a separate prerequisite.

## Provision the board data

Use the firmware binary and PTB for the test machine’s exact radio stepping, module vendor and board, plus its own beamforming calibration. On a machine running Asahi Linux, the calibration property is named `brcm,taurus-bf-cal-blob` on the Bluetooth device-tree node. Keep that binary property intact. Firmware and calibration remain local to the device.

Mount the writable EFI volume that will actually launch the installed OS. From the checkout run the following, substituting that volume and the three source file paths.

```sh
python3 tools/provision-bcm4388.py --esp "$EFI_VOLUME" \
  --firmware "$BOARD_BIN" --ptb "$BOARD_PTB" --calibration "$BOARD_CAL"
```

The loader reads `EFI/INFINITY/BCM4388/{firmware.bin,firmware.ptb,beamforming.bin}` from its boot volume. Provision the installed boot volume before the disk-only check. Files added only to separate installation media do not provision the installed volume.

## Installed desktop check

1. Boot the installed disk. Put a BLE device that supports numeric comparison into pairing mode. For this test use a public or static-random identity.
2. Open the **Bluetooth** menu on the desktop and start discovery. Select the peer, choose **Pair new device**, compare the six digits on both devices, and confirm if they match.
3. Disconnect, reconnect, and read the device model or battery level if the device offers that characteristic.
4. Reboot from disk. Select the saved peer and reconnect to verify persistence.
5. Disconnect, choose **Forget device**, and confirm. Reboot again. Verify the peer has lost its paired status and that secure reconnection requires pairing again. A discoverable peer can still appear in scan results.

If startup fails, record the desktop Bluetooth status, the test machine and radio IDs, and which EFI volume supplied the three files. The tested profiles are Battery Service and Device Information. Audio, input devices, phone messaging and BLE privacy address resolution have separate requirements.
