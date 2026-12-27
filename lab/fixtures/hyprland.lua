-- Minimal Hyprland configuration for the lab scenario `hyprland` (SPEC-0006).
-- Hyprland reads ~/.config/hypr/hyprland.lua; the scenario installs this file there.

-- Any output, at 1920x1080: the QEMU virtual display shows as Virtual-1.
hl.monitor({
    output   = "",
    mode     = "1920x1080",
    position = "auto",
    scale    = "1",
})
