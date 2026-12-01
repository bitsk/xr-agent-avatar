# xr-agent-avatar

Pluggable 3D Spatial Agent Companion module for openKylin XR 1.0 (Project Lumen / 知微 · Cortex).

The OpenXR desktop in Vultra draws the built-in **optical crystal core**, **origami sky bird**, and **porcelain spirit** with static meshes and the active environment's tint. The **light only** skin displays a taskbar indicator and a Fresnel highlight on the referred window. The compositor fits each placement to both eye views and keeps a three-degree gap around the focused window. A focused fullscreen surface or horizontal FOV below 50° retracts the companion.

The desktop owns the `companion.v1` capability. Shell chrome selects a skin with `CompanionSkin` and a `skin` field. A cognitive agent publishes `CompanionPresence` with state `docked`, `deictic` or `working`. Deictic requests carry a real surface ID and window-server generation. Working requests carry an integer progress percentage. Closing the cognitive connection returns the companion to its dock. See the [request schema](schemas/xr-agent-avatar.v1.schema.json).
