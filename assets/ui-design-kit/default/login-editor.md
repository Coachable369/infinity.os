# Authored login screen

The Login Screen section in Infinity Studio edits `assets/boot/login-screens.infinityui`.
Saving compiles `login-screens.iuit`; Studio previews that payload with the production
native compositor. The live and installed kernels consume the same payload.

Reuse the approved Precision panels, button surfaces, field artwork, fonts, emblem,
and header. No alternate window frame or icon family is introduced. Shared button
recipes apply unless an element explicitly overrides its surface settings.

Decorative images, text, and panels can be moved, restyled, hidden, or removed.
The password field and primary Sign In button must remain visible. Authentication
continues through the existing identity service; authored text cannot execute code.
Optional action buttons have explicit `Login:` roles in the inspector, independent
of their editable labels and IDs. Native action roles include account selection,
security key, account creation, recovery, options, shutdown, restart, network, and
accessibility. Removing an optional button removes its pointer target.

The password control always masks entered credentials. Studio renders a blank
credential field and never obtains a real user's password or identity data.

## Native motion survives visual edits

The editable **Sphere and Splash Animation** layer retains the native successful
authentication timeline through its Progress Hero role. Move, resize, fade, hide,
or remove this layer without replacing authentication behavior. The Preview
controls expose the 0–2400 ms drop, impact, and ripple phases using the native
renderer. Older login documents acquire the missing layer once; the saved
`explicitLoginMotion` marker preserves later intentional removal.

Animation repaints use the saved scene and its authored rectangle, never the
legacy wallpaper geometry. Live password and action-control regions are excluded
from decorative repaint damage. Reduced-motion preferences remain respected.

Verification: `./build-kit studio-login-tests` exercises round-trip persistence,
undo, credential constraints, and production pixels. `./build-kit login-layout-tests`
exercises the native parser, typed actions, visibility, and pointer targeting.
The screenshot is written to `builds/studio-login-preview.png`.

ISO delivery still requires rebuilding the UI-linked kernels. The incremental
Save & Update ISO path verifies login payload bytes in both live and installed
kernels. An already installed VM is not changed by updating the ISO.

Desktop navbar and widget editing is described in `desktop-editor.md`. Native
dropdown contents remain owned by their services.

## Per-element typography and backgrounds

The inspector reuses existing pickers and sliders: Font family selects one of the
46 immutable FontKit families (0 keeps the screen default); Sharpness adjusts
glyph coverage contrast from 0–100; Text glow applies a bounded same-color halo
from 0–100. Zero effect preserves legacy pixels. Effects are scoped to one layer,
never to the desktop font preference. Native canvas and installed screens use the
same painter and IUIT v12 records; v6–v11 retain their original defaults.

Border radius is always visible for surfaces. Editing it explicitly selects
Rounded corners, or Square at zero; Kit default remains available in Corners.
Edit Background selects the screen's existing image layer. Locked images expose
an explicit Unlock Image action; replacement retains geometry, fit and stacking,
resets the crop, and copies the selected raster into packaged boot assets.

## Ordered biometric sign-in

The native biometric action uses the existing shared button geometry and states.
Voice verification precedes face verification. The default button occupies 108 normalized height units. Its accessible action name is Sign In with Voice and Face.

### Biometric feedback

Center the shared voice waveform within the authored glass surface with a quarter-width inset on each side. The idle silhouette uses short bars. Listening opens the envelope in response to measured login microphone input. Preparing and verification use a traveling highlight, success a check and failure a retry arc. Keep the glyph stationary under reduced motion and restore the clean button surface before each repaint.

### Enrollment-independent microphone feedback

The existing biometric glass control also meters the selected login account before enrollment. When biometrics are unavailable, keep the waveform in the upper three-eighths (one-eighth top inset) and center “Biometrics Not Available” in the lower quarter. Reuse the existing Inter caption and sapphire surface. Availability changes only the caption/layout, never microphone amplitude. The meter yields to biometric capture and closes on account change or login exit. Silence stays quiet; no simulated speech or enrollment is implied.
