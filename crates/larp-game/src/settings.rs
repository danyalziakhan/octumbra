//! The title's graphics settings the layer offers the player (the
//! settings file and the menu over the game, `larp_hle::settings`):
//! where each lies in the title's settings block, its type, the values
//! offered, and when a change reaches the picture.
//!
//! The block (0x6F8 bytes) is the one `frame_settings_mgr_apply` takes
//! and makes current: a profile part at +0x10 and the system part at
//! +0x450, whose graphics part is at +0x460, its advanced graphics part
//! at +0x4E0 and its video part at +0x628. Offsets here are of the
//! block, as read in the title's code.

/// The size of a settings block.
pub const BLOCK_SIZE: usize = 0x6F8;

/// How a field is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One byte, 0 or 1.
    Bool,
    U32,
    I32,
    F32,
}

/// What an option sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A field of the title's settings block, at this offset.
    Field { at: usize, kind: Kind },
    /// The render size while an upscaler of ours answers the title's, as
    /// a part of the output size (`apps/larp` `fsr_render_size`).
    UpscalerScale,
    /// The driver's low latency mode (`larp_gpu::reflex`): 0 off, 1 on,
    /// 2 on with boost.
    Reflex,
    /// Experimental NVIDIA Reflex 2 Frame Warp: 0 off (default), 1 on.
    FrameWarp,
    /// The most Frame Warp turns a frame, in degrees
    /// (`larp_gpu::framewarp::set_reach`).
    FrameWarpReach,
    /// Adaptive pacing of the title's blocking flips
    /// (`larp_gpu::frame::set_frame_pacing`): 0 off, 1 on (default).
    FramePacing,
    /// What answers the title's upscaler (`larp_gpu::dlss`): 0 the
    /// title's own, 1 DLSS, 2 FSR.
    Upscaler,
    /// The upscaled picture's sharpening (`larp_gpu::sharpen`): 0 off
    /// to 1.
    Sharpening,
    /// Which sharpening filter runs on DLSS output (`larp_gpu::sharpen`):
    /// 0 AMD RCAS (default), 1 AMD CAS, 2 NVIDIA NIS.
    Sharpener,
    /// DLSS Ray Reconstruction: 0 off, 1 on.
    RayReconstruction,
    /// DLSS 5 neural rendering on the finished picture
    /// (`larp_gpu::dlss::nr`, experimental): 0 off, 1 on.
    NeuralRendering,
    /// The size its model works at, each side as a part of the picture's
    /// (`larp_gpu::dlss::nr::ask_scale`): 1, 0.75, 0.5 or 0.25.
    NeuralRenderingScale,
    /// Number of stacked DLSS 5 passes per frame (`larp_gpu::dlss::nr::ask_passes`):
    /// 1 (default), 2 or 3.
    NeuralRenderingPasses,
    /// DLSS 5 style (`larp_gpu::dlss::nr::ask_style`): 0 standard, 1 natural
    /// (default), 2 cinematic.
    NeuralRenderingStyle,
    /// DLSS 5 linear-light blend strength (`larp_gpu::dlss::nr::ask_strength`):
    /// 0.2 to 1.0.
    NeuralRenderingStrength,
    /// DLSS 5 local structure / micro-contrast (`larp_gpu::dlss::nr::ask_detail`):
    /// 0.0 to 1.0.
    NeuralRenderingDetail,
    /// DLSS 5 local tone strength (`larp_gpu::dlss::nr::ask_local_tone`):
    /// 0.0 (default) to 1.0.
    NeuralRenderingLocalTone,
    /// DLSS 5 skin detail strength (`larp_gpu::dlss::nr::ask_skin_detail`):
    /// -1.0 (auto) or 0.0 to 1.0.
    NeuralRenderingSkinDetail,
    /// DLSS 5 automatic character/foreground mask (`larp_gpu::dlss::nr::ask_auto_mask`):
    /// 1 on (default), 0 off.
    NeuralRenderingAutoMask,
    /// DLSS 5 model preset (`larp_gpu::dlss::nr::ask_preset`): 0 auto, 1 A, 2 B.
    NeuralRenderingPreset,
    /// The pictures frame generation makes to each of the title's frames
    /// (`larp_gpu::dlssfg`): 0 none, 1 to 3.
    FrameGeneration,
    /// What generates them (`larp_gpu::dlssfg`): 1 DLSS, 2 FSR.
    FrameGenerator,
    /// The levels below the title's choice every streamed texture is asked
    /// for (`larp_gpu::cardmem` `ask_texture_drop`): 0 to 2.
    TextureDetail,
    /// What a shortage of video memory cuts (`larp_gpu::cardmem` `ask_texture_cut_mode`):
    /// 0 protects near textures (default), 1 cuts all as 0.9.2 does, 2 the player's value for each group.
    TextureCutMode,
    /// How a shortage of video memory cuts one distance group of textures
    /// (`larp_gpu::cardmem` `ask_texture_cut`): 0 as 0.9.2, 1 later, 2 never, 3 once.
    TextureCut(TextureGroup),
    /// How much of the bias the title gives its material textures for the
    /// upscaler is used (`larp_gpu::ask_texture_sharpness`): 0 all of it
    /// (default), 1 one level softer, 2 none.
    TextureSharpness,
    /// Whether the title's anisotropic samplers filter at 16x
    /// (`larp_gpu::ask_aniso16`): 0 at its own level, 1 at 16x (default).
    AnisotropicFiltering,
    /// The block size of large 3D model buffers (`larp_gpu::pieces`
    /// `ask_small_geometry_blocks`): 0 chosen for the card (default), 1 always 1 MB.
    SmallGeometryBlocks,
    /// Less grain in fog, in ray-traced lamp shadows and at the sun's shadow edges, and the real outline of leaves and
    /// fences in its ray-traced ones (`larp_gpu::smoothing`): 0 as the title, 1 on (default).
    FogSmoothing,
    LampShadowSmoothing,
    SunShadowSmoothing,
    SunShadowOutlines,
    /// Whether the camera flight after loading a save is left out (`apps/larp` `startup`):
    /// 0 as the title (default), 1 left out.
    FasterStartup,
    /// Zooms the pause menu map out twice as far.
    MapZoomOut,
    MapZoomIn,
    /// Whether the title hands its reflections on unfiltered for Ray Reconstruction to clean
    /// (`larp_gpu::rrraw`): 0 off, 1 on.
    RawReflections,
    /// The title's first-person camera: 0 off, 1 on.
    FirstPerson,
    /// Horizontal field of view in whole degrees at 16:9. Default leaves the camera alone.
    FirstPersonFov,
    /// The title's depth of field: 0 left out, 1 kept (the title's own look).
    DepthOfField,
    /// How much of a screen effect stays, in percent. 100 is the title's own look.
    EffectStrength(EffectStrength),
    /// A size, two u32 fields of the title's settings block: the width at
    /// `width_at`, the height at `height_at`. Its choices' values are
    /// [`size`]'s.
    OutputSize { width_at: usize, height_at: usize },
    /// How the presentation window is shown (`larp_gpu::ask_display_mode`):
    /// 0 windowed, 1 borderless fullscreen (default; Alt+Enter toggles).
    DisplayMode,
    /// HDR10 output (`larp_gpu::hdr::ask_hdr`): 0 off (SDR), 1 on (HDR10).
    Hdr,
    /// Nits the title's interface planes and the layer's overlays are
    /// shown at on an HDR10 output (`larp_gpu::hdr::ask_paper_white`).
    HdrPaperWhite,
    /// Composite draw distance scale (`lod_scale` and, for `< 100%`, inverse
    /// `small_cull_threshold`) applied dynamically to un-overridden fields.
    DrawScale,
    /// Live ambient & scenario pedestrian crowd density multiplier (`larp_hle::population`).
    CrowdDensity,
    /// Live road & parked vehicle traffic density multiplier (`larp_hle::population`).
    TrafficDensity,
    /// Live strength of the picture's yellow cast (`larp_gpu::color_filter`).
    YellowTint,
    /// Performance overlay size relative to the monitor's text scale.
    PanelScale,
    /// Host virtual key for cycling the performance overlay. Zero disables it.
    PanelKey(&'static str),
    /// Live override of the launcher rain fix. Default follows LARP_RAIN_FIX.
    RainFix,
    /// When the performance advisor shows alerts or its limiter bar
    /// (`larp_gpu::overlay::advisor::Mode`): 0 off, 1 auto (problems only,
    /// default), 2 always.
    PerfAlerts,
    PerfOverlay,
    /// How strong one of the pad's sticks is (`larp_hle` `gameinput::sticks`).
    StickSensitivity(Stick),
    /// How one of the pad's sticks answers small moves: 0 linear, 1 quadratic.
    StickCurve(Stick),
    /// One of the controller's options ([`ControllerOption`]): 0 off, 1 on
    /// where it does not say otherwise; a button's remap, or what one of a
    /// DualSense Edge's back buttons presses.
    Controller(ControllerOption),
}

/// One of the pad's sticks ([`Target::StickSensitivity`], [`Target::StickCurve`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stick {
    Left,
    Right,
}

impl Target {
    /// The text of what the layer does with one of its own options left
    /// at default. Title fields and profile-dependent options have no
    /// single fixed value.
    pub const fn layer_default(self) -> Option<&'static str> {
        match self {
            Target::Field { .. } | Target::OutputSize { .. } => None,
            Target::Upscaler => Some("DLSS where the card has it, else FSR"),
            Target::UpscalerScale => None,
            Target::Sharpening => Some("off"),
            Target::RayReconstruction => Some("on"),
            Target::NeuralRendering => Some("off"),
            Target::NeuralRenderingScale => Some("100%"),
            Target::NeuralRenderingPasses => Some("1x"),
            Target::NeuralRenderingStyle => Some("natural"),
            Target::NeuralRenderingStrength => Some("100%"),
            Target::NeuralRenderingDetail => Some("100%"),
            Target::NeuralRenderingLocalTone => Some("0%"),
            Target::NeuralRenderingSkinDetail => Some("auto"),
            Target::NeuralRenderingAutoMask => Some("on"),
            Target::NeuralRenderingPreset => Some("auto"),
            Target::Sharpener => Some("rcas"),
            Target::Reflex => Some("on"),
            Target::FrameWarp => Some("off"),
            Target::FrameWarpReach => Some("1.9"),
            Target::FramePacing => Some("on"),
            Target::FrameGeneration => Some("off"),
            Target::FrameGenerator => Some("DLSS where the card has it, else FSR"),
            Target::TextureDetail => Some("full"),
            Target::TextureCutMode => Some("protect near"),
            // The same as protect near, so that custom starts from it.
            Target::TextureCut(TextureGroup::Nearest | TextureGroup::Near) => Some("never cut"),
            Target::TextureCut(TextureGroup::Middle) => Some("cut once"),
            Target::TextureCut(TextureGroup::Farther) => Some("cut later"),
            Target::TextureCut(TextureGroup::Far) => Some("standard"),
            Target::TextureSharpness => Some("sharp"),
            Target::AnisotropicFiltering => Some("on"),
            Target::SmallGeometryBlocks => Some("off"),
            Target::FogSmoothing | Target::LampShadowSmoothing | Target::SunShadowSmoothing | Target::SunShadowOutlines => Some("on"),
            Target::FasterStartup => Some("off"),
            Target::MapZoomOut | Target::MapZoomIn => Some("1x"),
            Target::RawReflections => Some("on"),
            Target::FirstPerson => Some("off"),
            Target::FirstPersonFov => Some("game"),
            Target::Controller(ControllerOption::Connection) => Some("auto"),
            Target::Controller(ControllerOption::VibrationStrength) => Some("10"),
            Target::Controller(ControllerOption::HapticsBoost) => Some("off"),
            Target::Controller(ControllerOption::Touchpad) => Some("map and swipes"),
            Target::Controller(ControllerOption::TouchInvert | ControllerOption::MuteButton | ControllerOption::WantedStars | ControllerOption::SwipeHoldUp | ControllerOption::SwipeHoldDown | ControllerOption::SwipeHoldLeft | ControllerOption::SwipeHoldRight | ControllerOption::AlwaysOnStiffness) => Some("off"),
            Target::Controller(ControllerOption::TouchSpeed) => Some("5"),
            Target::Controller(ControllerOption::SpeakerVolume | ControllerOption::TriggerStrength) => Some("10"),
            Target::Controller(ControllerOption::LightBarColor) => Some("controller's own"),
            Target::Controller(ControllerOption::FirstLightBar | ControllerOption::SecondLightBar) => Some("light bar color"),
            Target::Controller(ControllerOption::AimTrigger | ControllerOption::ShootTrigger | ControllerOption::BrakeTrigger | ControllerOption::GasTrigger) => Some("match trigger strength"),
            Target::Controller(ControllerOption::SwipeUp) => Some("d-pad up"),
            Target::Controller(ControllerOption::SwipeDown) => Some("d-pad down"),
            Target::Controller(ControllerOption::SwipeLeft) => Some("d-pad left"),
            Target::Controller(ControllerOption::SwipeRight) => Some("d-pad right"),
            Target::Controller(ControllerOption::RemapCross | ControllerOption::RemapDriveCross | ControllerOption::RemapBoatCross | ControllerOption::RemapFlyCross | ControllerOption::RemapDroneCross) => Some("cross / A"),
            Target::Controller(ControllerOption::RemapCircle | ControllerOption::RemapDriveCircle | ControllerOption::RemapBoatCircle | ControllerOption::RemapFlyCircle | ControllerOption::RemapDroneCircle) => Some("circle / B"),
            Target::Controller(ControllerOption::RemapSquare | ControllerOption::RemapDriveSquare | ControllerOption::RemapBoatSquare | ControllerOption::RemapFlySquare | ControllerOption::RemapDroneSquare) => Some("square / X"),
            Target::Controller(ControllerOption::RemapTriangle | ControllerOption::RemapDriveTriangle | ControllerOption::RemapBoatTriangle | ControllerOption::RemapFlyTriangle | ControllerOption::RemapDroneTriangle) => Some("triangle / Y"),
            Target::Controller(ControllerOption::RemapL1 | ControllerOption::RemapDriveL1 | ControllerOption::RemapBoatL1 | ControllerOption::RemapFlyL1 | ControllerOption::RemapDroneL1) => Some("L1 / LB"),
            Target::Controller(ControllerOption::RemapR1 | ControllerOption::RemapDriveR1 | ControllerOption::RemapBoatR1 | ControllerOption::RemapFlyR1 | ControllerOption::RemapDroneR1) => Some("R1 / RB"),
            Target::Controller(ControllerOption::RemapL2 | ControllerOption::RemapDriveL2 | ControllerOption::RemapBoatL2 | ControllerOption::RemapFlyL2 | ControllerOption::RemapDroneL2) => Some("L2 / LT"),
            Target::Controller(ControllerOption::RemapR2 | ControllerOption::RemapDriveR2 | ControllerOption::RemapBoatR2 | ControllerOption::RemapFlyR2 | ControllerOption::RemapDroneR2) => Some("R2 / RT"),
            Target::Controller(ControllerOption::RemapL3 | ControllerOption::RemapDriveL3 | ControllerOption::RemapBoatL3 | ControllerOption::RemapFlyL3 | ControllerOption::RemapDroneL3) => Some("L3 / LS"),
            Target::Controller(ControllerOption::RemapR3 | ControllerOption::RemapDriveR3 | ControllerOption::RemapBoatR3 | ControllerOption::RemapFlyR3 | ControllerOption::RemapDroneR3) => Some("R3 / RS"),
            Target::Controller(ControllerOption::RemapUp | ControllerOption::RemapDriveUp | ControllerOption::RemapBoatUp | ControllerOption::RemapFlyUp | ControllerOption::RemapDroneUp) => Some("d-pad up"),
            Target::Controller(ControllerOption::RemapDown | ControllerOption::RemapDriveDown | ControllerOption::RemapBoatDown | ControllerOption::RemapFlyDown | ControllerOption::RemapDroneDown) => Some("d-pad down"),
            Target::Controller(ControllerOption::RemapLeft | ControllerOption::RemapDriveLeft | ControllerOption::RemapBoatLeft | ControllerOption::RemapFlyLeft | ControllerOption::RemapDroneLeft) => Some("d-pad left"),
            Target::Controller(ControllerOption::RemapRight | ControllerOption::RemapDriveRight | ControllerOption::RemapBoatRight | ControllerOption::RemapFlyRight | ControllerOption::RemapDroneRight) => Some("d-pad right"),
            Target::Controller(ControllerOption::RemapOptions | ControllerOption::RemapDriveOptions | ControllerOption::RemapBoatOptions | ControllerOption::RemapFlyOptions | ControllerOption::RemapDroneOptions) => Some("options / Menu"),
            Target::Controller(ControllerOption::RemapTouchpad | ControllerOption::RemapDriveTouchpad | ControllerOption::RemapBoatTouchpad | ControllerOption::RemapFlyTouchpad | ControllerOption::RemapDroneTouchpad) => Some("touchpad click / View"),
            Target::Controller(ControllerOption::LeftPaddle | ControllerOption::RightPaddle | ControllerOption::LeftFn | ControllerOption::RightFn) => Some("off"),
            Target::DepthOfField | Target::Controller(_) => Some("on"),
            Target::DisplayMode => Some("borderless"),
            Target::Hdr => Some("off"),
            Target::HdrPaperWhite => Some("150"),
            Target::RainFix => Some("launcher"),
            Target::PanelKey(default) => Some(default),
            Target::PerfAlerts => Some("problems"),
            Target::PerfOverlay => Some("off"),
            Target::YellowTint => Some("100%"),
            Target::StickCurve(_) => Some("linear"),
            Target::DrawScale
            | Target::CrowdDensity
            | Target::TrafficDensity
            | Target::PanelScale
            | Target::EffectStrength(_)
            | Target::StickSensitivity(_) => Some("100%"),
        }
    }

    /// Whether it sets fields of the title's settings block (else it is one
    /// of the layer's own options).
    pub const fn in_block(self) -> bool {
        match self {
            Target::Field { .. } | Target::OutputSize { .. } | Target::DrawScale => true,
            Target::UpscalerScale
            | Target::Reflex
            | Target::FrameWarp
            | Target::FrameWarpReach
            | Target::FramePacing
            | Target::Upscaler
            | Target::Sharpening
            | Target::Sharpener
            | Target::RayReconstruction
            | Target::NeuralRendering
            | Target::NeuralRenderingScale
            | Target::NeuralRenderingPasses
            | Target::NeuralRenderingStyle
            | Target::NeuralRenderingStrength
            | Target::NeuralRenderingDetail
            | Target::NeuralRenderingLocalTone
            | Target::NeuralRenderingSkinDetail
            | Target::NeuralRenderingAutoMask
            | Target::NeuralRenderingPreset
            | Target::FrameGeneration
            | Target::FrameGenerator
            | Target::TextureDetail
            | Target::TextureCutMode
            | Target::TextureCut(_)
            | Target::TextureSharpness
            | Target::AnisotropicFiltering
            | Target::SmallGeometryBlocks
            | Target::FogSmoothing
            | Target::LampShadowSmoothing
            | Target::SunShadowSmoothing
            | Target::SunShadowOutlines
            | Target::FasterStartup
            | Target::MapZoomOut
            | Target::MapZoomIn
            | Target::RawReflections
            | Target::FirstPerson
            | Target::FirstPersonFov
            | Target::DepthOfField
            | Target::EffectStrength(_)
            | Target::DisplayMode
            | Target::Hdr
            | Target::HdrPaperWhite
            | Target::CrowdDensity
            | Target::TrafficDensity
            | Target::YellowTint
            | Target::PanelScale
            | Target::RainFix
            | Target::PanelKey(_)
            | Target::PerfAlerts
            | Target::PerfOverlay
            | Target::StickSensitivity(_)
            | Target::StickCurve(_)
            | Target::Controller(_) => false,
        }
    }
}

/// An option of the controller that the title's menus do not have
/// ([`Target::Controller`]): those of the PS5 build's menus that the Xbox
/// build has not, what each button presses, and a DualSense Edge's back
/// buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerOption {
    /// The light bar shows the title's colours (police pursuit).
    LightBar,
    /// Phone, calls, GPS and police radio play on the controller's speaker:
    /// 0 off, 1 there alone, 2 on the normal output too.
    Speaker,
    /// The police radio among them.
    CopScanner,
    /// How the pad's haptics and speaker reach it: 0 the cable while it is
    /// in, 1 Bluetooth, 2 the cable alone.
    Connection,
    /// How strong a DualSense vibrates (Vibration Strength), the same over USB
    /// and Bluetooth, as a part of a PS5's at its default: the default 10 is
    /// 1, 1 to 9 a tenth each, 0 off.
    VibrationStrength,
    /// Times how much Vibration Strength goes (Haptics Boost): off 1, as on a
    /// PS5, up to 10 at max, about an Xbox controller's.
    HapticsBoost,
    /// What fingers on the touchpad do: 0 nothing, 1 the map, 2 the map and
    /// D-pad swipes (the default), 3 the swipes alone.
    Touchpad,
    /// Whether the map goes along with a finger on the touchpad, rather than
    /// the view: off unless chosen.
    TouchInvert,
    /// How far the touchpad moves the map and how short a swipe may be: 1 unless
    /// chosen.
    TouchSpeed,
    /// The volume of the controller's speaker, as its report carries it: the
    /// PS5's own, the loudest there is, unless chosen.
    SpeakerVolume,
    /// What a press of the mute button mutes: 0 nothing, 1 the controller's
    /// speaker. Nothing unless chosen.
    MuteButton,
    /// How strong the adaptive triggers are: 10 as the title has them, 0 off.
    /// The launcher's choice, else 10, unless chosen.
    TriggerStrength,
    /// The light bar's colour while the title does not light it: 1 to 7, in the
    /// menu's order. The controller's own, or the launcher's, unless chosen.
    LightBarColor,
    /// The phone's sounds, calls and the GPS among the speaker's.
    PhoneSpeaker,
    /// What a swipe on the touchpad presses during gameplay: 0 nothing, 1 to 16
    /// in the menu's order. Its D-pad direction unless chosen.
    SwipeUp,
    SwipeDown,
    SwipeLeft,
    SwipeRight,
    /// What is held down while the finger stays after the swipe: nothing more
    /// than the swipe unless chosen.
    SwipeHoldUp,
    SwipeHoldDown,
    SwipeHoldLeft,
    SwipeHoldRight,
    /// The light bar's color for each of the two characters: as Light Bar
    /// Color's, 1 to 7. That one unless chosen.
    FirstLightBar,
    SecondLightBar,
    /// The wanted stars on a DualSense's player lights: off unless chosen.
    WantedStars,
    /// Each trigger's own strength (as [`Self::TriggerStrength`], 0 off): L2
    /// and R2 on foot and as a passenger, and in the driver's seat. Trigger
    /// Strength's unless chosen, and wherever the seat is not sure.
    AimTrigger,
    ShootTrigger,
    BrakeTrigger,
    GasTrigger,
    /// A light, steady resistance on both triggers while the title sets none
    /// on them: 1 to 10, off unless chosen.
    AlwaysOnStiffness,
    /// What each button presses on foot, and in a seat whose set has nothing chosen:
    /// 1 to 16, in the order of [`ControllerOption::RemapCross`] and on. Itself unless chosen.
    RemapCross,
    RemapCircle,
    RemapSquare,
    RemapTriangle,
    RemapL1,
    RemapR1,
    RemapL2,
    RemapR2,
    RemapL3,
    RemapR3,
    RemapUp,
    RemapDown,
    RemapLeft,
    RemapRight,
    RemapOptions,
    RemapTouchpad,
    /// What each button presses driving a car or a bike:
    /// 1 to 16, in the order of [`ControllerOption::RemapDriveCross`] and on. Itself unless chosen.
    RemapDriveCross,
    RemapDriveCircle,
    RemapDriveSquare,
    RemapDriveTriangle,
    RemapDriveL1,
    RemapDriveR1,
    RemapDriveL2,
    RemapDriveR2,
    RemapDriveL3,
    RemapDriveR3,
    RemapDriveUp,
    RemapDriveDown,
    RemapDriveLeft,
    RemapDriveRight,
    RemapDriveOptions,
    RemapDriveTouchpad,
    /// What each button presses steering a boat:
    /// 1 to 16, in the order of [`ControllerOption::RemapBoatCross`] and on. Itself unless chosen.
    RemapBoatCross,
    RemapBoatCircle,
    RemapBoatSquare,
    RemapBoatTriangle,
    RemapBoatL1,
    RemapBoatR1,
    RemapBoatL2,
    RemapBoatR2,
    RemapBoatL3,
    RemapBoatR3,
    RemapBoatUp,
    RemapBoatDown,
    RemapBoatLeft,
    RemapBoatRight,
    RemapBoatOptions,
    RemapBoatTouchpad,
    /// What each button presses flying a plane, a helicopter or a blimp:
    /// 1 to 16, in the order of [`ControllerOption::RemapFlyCross`] and on. Itself unless chosen.
    RemapFlyCross,
    RemapFlyCircle,
    RemapFlySquare,
    RemapFlyTriangle,
    RemapFlyL1,
    RemapFlyR1,
    RemapFlyL2,
    RemapFlyR2,
    RemapFlyL3,
    RemapFlyR3,
    RemapFlyUp,
    RemapFlyDown,
    RemapFlyLeft,
    RemapFlyRight,
    RemapFlyOptions,
    RemapFlyTouchpad,
    /// What each button presses flying a drone:
    /// 1 to 16, in the order of [`ControllerOption::RemapDroneCross`] and on. Itself unless chosen.
    RemapDroneCross,
    RemapDroneCircle,
    RemapDroneSquare,
    RemapDroneTriangle,
    RemapDroneL1,
    RemapDroneR1,
    RemapDroneL2,
    RemapDroneR2,
    RemapDroneL3,
    RemapDroneR3,
    RemapDroneUp,
    RemapDroneDown,
    RemapDroneLeft,
    RemapDroneRight,
    RemapDroneOptions,
    RemapDroneTouchpad,
    /// The pad button each back button of a DualSense Edge presses beside its
    /// own: 1 to 16, in the order of the remap options. None unless chosen.
    LeftPaddle,
    RightPaddle,
    LeftFn,
    RightFn,
}

impl ControllerOption {
    /// How many there are: each has its number, from 0.
    pub const COUNT: usize = ControllerOption::RightFn as usize + 1;
}

/// The distance groups of streamed textures ([`Target::TextureCut`]).
/// Numbered as `larp_gpu::cardmem` `ask_texture_cut` takes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureGroup {
    Far = 0,
    Farther = 1,
    Middle = 2,
    Near = 3,
    Nearest = 4,
}

/// A screen effect with a strength (`larp_hle::effect_strength`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectStrength {
    Vignette,
    /// The darker vignette when aiming or moving fast.
    AimVignette,
    /// The screen gradient that darkens or tints the edges.
    DarkEdges,
    HeatHaze,
    FilmGrain,
    /// Lens distortion and color fringes.
    LensDistortion,
    Bloom,
    LensFlares,
}

/// A size as one number, a [`Choice`]'s value for [`Target::OutputSize`]:
/// width x 65536 + height. Both sides are below 65536, so the number is
/// below 2^32 and an f64 holds it exactly; [`size_of`] gives the two back.
pub const fn size(width: u32, height: u32) -> f64 {
    (width as u64 * 65536 + height as u64) as f64
}

/// The width and the height of a number made by [`size`].
pub fn size_of(v: f64) -> (u32, u32) {
    let n = v as u64;
    ((n >> 16) as u32, (n & 0xFFFF) as u32)
}

/// The output sizes in the title's own fixed mode list (all 16:9). Any
/// other size of the Resolution option needs `larp-ultrawide`'s
/// any-resolution patches to be shown at that size.
pub const TITLE_SIZES: [(u32, u32); 5] = [
    (3840, 2160),
    (2560, 1440),
    (1920, 1080),
    (1664, 936),
    (1280, 720),
];

/// Whether the title lists `(width, height)` itself ([`TITLE_SIZES`]).
pub fn title_lists(width: u32, height: u32) -> bool {
    TITLE_SIZES.contains(&(width, height))
}

/// Display families used to group output presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aspect {
    R16_9,
    R16_10,
    R21_9,
    R32_9,
    R3_2,
    R4_3,
}

impl Aspect {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::R16_9 => "16:9",
            Self::R16_10 => "16:10",
            Self::R21_9 => "21:9",
            Self::R32_9 => "32:9",
            Self::R3_2 => "3:2",
            Self::R4_3 => "4:3",
        }
    }
}

/// Match within a factor of 1.03 in either direction. The bands do not
/// overlap, including the common 64:27 through 12:5 ultrawide formats.
pub fn aspect_group(w: u32, h: u32) -> Option<Aspect> {
    if w == 0 || h == 0 {
        return None;
    }
    [
        (Aspect::R16_9, 16, 9),
        (Aspect::R16_10, 16, 10),
        (Aspect::R21_9, 21, 9),
        (Aspect::R32_9, 32, 9),
        (Aspect::R3_2, 3, 2),
        (Aspect::R4_3, 4, 3),
    ]
    .into_iter()
    .find_map(|(group, x, y)| {
        let (a, b) = (u64::from(w) * y, u64::from(h) * x);
        (a.max(b) * 100 <= a.min(b) * 103).then_some(group)
    })
}

/// The largest the title's UI plane (its second set of back buffers) gets
/// for a `width` x `height` output, for the back-buffer budget: 3840x2160
/// for the sizes it lists; for any other, the size `larp-ultrawide` lays
/// the UI out at with default HUD scale, including the pause map adjustment
/// at native scale. On Series S the patches set the plane's target to this
/// size while `larp_hle` keeps `uiResolution` at 3840x2160.
pub fn ui_plane(width: u32, height: u32) -> (u32, u32) {
    if width == 0 || height == 0 || title_lists(width, height) {
        return (3840, 2160);
    }
    let (w, h) = (f64::from(width), f64::from(height));
    let mut k = (2160.0 / h)
        .max(3840.0 / w)
        .max(1.0)
        .min(16384.0 / w.max(h));
    if (k - 1.0).abs() <= 1e-3 {
        if u64::from(width) * 9 == u64::from(height) * 16 {
            return (width, height);
        }
        k = 1.01;
    }
    ((w * k).round() as u32, (h * k).round() as u32)
}

/// The size a `LARP_RESOLUTION`-style text names, if it is one of the
/// Resolution option's choices (case ignored, e.g. `2560x1600`).
pub fn output_choice(text: &str) -> Option<(u32, u32)> {
    let def = SETTINGS
        .iter()
        .find(|s| matches!(s.target, Target::OutputSize { .. }))?;
    def.choices
        .iter()
        .find(|c| c.text.eq_ignore_ascii_case(text.trim()))
        .map(|c| size_of(c.value))
}

/// When a changed value reaches the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// While it runs: the title does not list the field among those
    /// whose change needs a restart (`frame_settings_needs_restart_cmp`),
    /// and the change goes the way the title's own changes go (its
    /// settings manager's set, then its commit at the manager's update).
    Now,
    /// While it runs, by the title's frame reset: the title lists the
    /// field among those whose change it keeps apart
    /// (`frame_settings_needs_restart_cmp`). Its settings manager's set
    /// puts such a change into its restart-pending block and asks for a
    /// frame reset; at the next frame boundary the render thread commits
    /// the block, gives the alias pool back, runs the 48 callbacks that
    /// make the targets, pools and passes again from the current
    /// settings, and builds the pool anew (the frame reset).
    /// The change goes to the same set as one that takes
    /// effect at once.
    Reset,
    /// At the next start, for the reason given. Only [`Setting::at_launch`]
    /// options are excluded from the file and menu.
    Start(&'static str),
}

/// The page of the menu and the section of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Fields whose effect was read in the title's code or measured, and
    /// the layer's own options.
    Picture,
    /// The title's own graphics fields, which its console menu does not show.
    Engine,
    /// The controller's options: the DualSense's, what each button presses,
    /// and a DualSense Edge's back buttons.
    Controller,
}

/// One value offered: its text in the file and the menu, and the number
/// stored (as the field's kind; for one of the layer's own options, as its
/// [`Target`] says).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    pub text: &'static str,
    pub value: f64,
}

/// One option: of the file and the menu, or given at the launch alone
/// ([`Setting::at_launch`]).
#[derive(Debug, Clone, Copy)]
pub struct Setting {
    /// The file's key (ours, not the title's); the option's name in the log.
    pub key: &'static str,
    pub page: Page,
    pub label: &'static str,
    /// What it does, in one line.
    pub about: &'static str,
    pub target: Target,
    pub choices: &'static [Choice],
    pub when: When,
    /// An environment variable that sets the same thing and wins over
    /// the file.
    pub env: Option<&'static str>,
}

impl Setting {
    /// Shared by settings.ini readers in the launcher and runtime. Aliases
    /// resolve only to declared choices, never an arbitrary virtual key.
    pub fn choice_index(&self, value: &str) -> Option<usize> {
        let value = if matches!(self.target, Target::PanelKey(_)) {
            match value.to_ascii_lowercase().as_str() {
                "none" | "disabled" => "off",
                "ins" => "insert",
                "pgup" | "page up" => "pageup",
                "pgdn" | "page down" => "pagedown",
                "scrlk" | "scroll lock" => "scrolllock",
                "prtsc" | "print screen" => "printscreen",
                _ => value,
            }
        } else if matches!(self.target, Target::EffectStrength(_)) {
            // These were switches before.
            match value.to_ascii_lowercase().as_str() {
                "off" | "false" | "no" | "0" => "0%",
                "on" | "true" | "yes" | "1" => "100%",
                _ => value,
            }
        } else {
            value
        };
        self.choices.iter().position(|c| c.text.eq_ignore_ascii_case(value)).or_else(|| {
            let number = value.parse::<f64>().ok().or_else(|| {
                // Older files may name a level that is no longer offered.
                let level = QUALITY.iter().find(|c| c.text.eq_ignore_ascii_case(value))?.value;
                (self.offered(level) != level).then_some(level)
            })?;
            let number = self.offered(number);
            self.choices.iter().position(|c| (c.value - number).abs() < 1e-4)
        })
    }

    /// The offered level the title draws exactly like `value`, else `value` itself.
    pub fn offered(&self, value: f64) -> f64 {
        SAME_LEVEL
            .iter()
            .find(|(key, level, _)| *key == self.key && (level - value).abs() < 1e-4)
            .map_or(value, |&(_, _, same)| same)
    }

    /// The choice a player has who never chose one, by name. None where it depends on the card, the display
    /// or another setting. An engine tweak starts with its PS5 Pro level.
    pub fn start_choice(&self) -> Option<&'static str> {
        use ControllerOption as C;
        let text = match (self.key, self.target) {
            // The title sets no cap of its own and shows a frame at every second refresh of 60 Hz.
            ("frame_rate", _) => "30",
            ("sync_interval", _) => "2",
            ("taa", _) => "1",
            ("scaling_mode", _) => "1/1",
            ("motion_blur_strength", _) => "3",
            ("gamma", _) => "15",
            ("hdr_peak_brightness", _) => "1000",
            ("hdr_black_level" | "hdr_brightness", _) => "50",
            // These follow the launcher's own controller options.
            (_, Target::Controller(C::Connection | C::VibrationStrength | C::TriggerStrength)) => return None,
            // In a vehicle a button follows the one on foot.
            (key, _) if key.starts_with("controller_remap_") => return None,
            _ if self.page == Page::Engine => console_levels(self.key)?[2],
            _ => self.target.layer_default()?,
        };
        self.choices.iter().find(|c| c.text == text).map(|c| c.text)
    }

    /// The launcher calls the profile-dependent upscaler default Auto.
    pub fn is_default_value(&self, value: &str) -> bool {
        // An engine tweak always has a level of its own. See [`CONSOLE_LEVELS`].
        (self.page != Page::Engine && value.eq_ignore_ascii_case("default"))
            || (self.target == Target::UpscalerScale && value.eq_ignore_ascii_case("auto"))
    }

    /// Whether the option is given at the launch alone, by its environment
    /// variable: the output size, which the launcher passes through
    /// `LARP_RESOLUTION` instead of writing into `settings.ini`.
    pub const fn at_launch(&self) -> bool {
        matches!(self.target, Target::OutputSize { .. })
    }
}

/// An option given at the launch alone has a variable to be given by.
const _: () = {
    let mut i = 0;
    while i < SETTINGS.len() {
        assert!(!SETTINGS[i].at_launch() || SETTINGS[i].env.is_some());
        i += 1;
    }
};

const fn c(text: &'static str, value: f64) -> Choice {
    Choice { text, value }
}

// Keep the INI text and the slider's numeric steps identical.
macro_rules! numbers {
    ($($angle:literal),+ $(,)?) => {
        &[$(c(stringify!($angle), $angle as f64)),+]
    };
}

const SWITCH: &[Choice] = &[c("off", 0.0), c("on", 1.0)];

/// Haptics Boost's levels, times Vibration Strength: off is as on a PS5, max
/// ten times that, as far as the controller goes without buzz or engine
/// sound, and the others evenly between.
pub const HAPTICS_BOOSTS: &[Choice] =
    &[c("off", 1.0), c("low", 3.25), c("medium", 5.5), c("high", 7.75), c("max", 10.0)];

/// What a controller button presses ([`ControllerOption::RemapCross`] and on):
/// any of them, in this order, by its PlayStation and Xbox names.
const ANY_BUTTON: &[Choice] = &[
    c("cross / A", 1.0),
    c("circle / B", 2.0),
    c("square / X", 3.0),
    c("triangle / Y", 4.0),
    c("L1 / LB", 5.0),
    c("R1 / RB", 6.0),
    c("L2 / LT", 7.0),
    c("R2 / RT", 8.0),
    c("L3 / LS", 9.0),
    c("R3 / RS", 10.0),
    c("d-pad up", 11.0),
    c("d-pad down", 12.0),
    c("d-pad left", 13.0),
    c("d-pad right", 14.0),
    c("options / Menu", 15.0),
    c("touchpad click / View", 16.0),
];

/// The light bar colours a player can choose, in the menu's order.
const LIGHT_BAR_COLORS: &[Choice] = &[
    c("blue", 1.0), c("red", 2.0), c("amber", 3.0), c("magenta", 4.0), c("green", 5.0), c("purple", 6.0),
    c("white", 7.0),
];

/// The pad buttons a back button can press.
const PAD_BUTTONS: &[Choice] = &[
    c("off", 0.0), c("cross", 1.0), c("circle", 2.0), c("square", 3.0), c("triangle", 4.0), c("L1", 5.0),
    c("R1", 6.0), c("L2", 7.0), c("R2", 8.0), c("L3", 9.0), c("R3", 10.0), c("d-pad up", 11.0),
    c("d-pad down", 12.0), c("d-pad left", 13.0), c("d-pad right", 14.0), c("options", 15.0), c("touchpad click", 16.0),
];

/// Always On Stiffness: off, then 1 (barely there) to 10 (the full 8 of 8).
const STIFFNESS_LEVELS: &[Choice] = &[
    c("off", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("5", 5.0), c("6", 6.0), c("7", 7.0),
    c("8", 8.0), c("9", 9.0), c("10", 10.0),
];

/// Trigger Strength's levels, which each trigger's own strength shares: 10
/// is as on PS5, 11 to 20 stronger, up to the controller's full at 20.
const TRIGGER_LEVELS: &[Choice] = &[
    c("off", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("5", 5.0), c("6", 6.0), c("7", 7.0),
    c("8", 8.0), c("9", 9.0), c("10", 10.0), c("11", 11.0), c("12", 12.0), c("13", 13.0), c("14", 14.0),
    c("15", 15.0), c("16", 16.0), c("17", 17.0), c("18", 18.0), c("19", 19.0), c("20", 20.0),
];

/// The title's quality levels (its enum table 0x146D70D18 also has
/// Custom 4 and Special 5, which are not offered).
const QUALITY: &[Choice] = &[c("low", 0.0), c("medium", 1.0), c("high", 2.0), c("ultra", 3.0)];

// The title (1.0.2.1) draws some levels exactly alike. They are offered once, under the lowest name.
// [`SAME_LEVEL`] keeps the other names working in files and profiles.
const UP_TO_MEDIUM: &[Choice] = &[c("low", 0.0), c("medium", 1.0)];
const WITHOUT_ULTRA: &[Choice] = &[c("low", 0.0), c("medium", 1.0), c("high", 2.0)];
const LOW_OR_HIGH: &[Choice] = &[c("low", 0.0), c("high", 2.0)];
const WITHOUT_MEDIUM: &[Choice] = &[c("low", 0.0), c("high", 2.0), c("ultra", 3.0)];

/// A level that is not offered, and the offered one the title draws exactly like it.
const SAME_LEVEL: &[(&str, f64, f64)] = &[
    ("reflection_quality", 2.0, 1.0),
    ("reflection_quality", 3.0, 1.0),
    ("lighting_quality", 2.0, 1.0),
    ("lighting_quality", 3.0, 1.0),
    ("alpha_transmission", 2.0, 1.0),
    ("alpha_transmission", 3.0, 1.0),
    ("rt_directional_shadows", 2.0, 1.0),
    ("rt_directional_shadows", 3.0, 1.0),
    ("rt_local_shadows", 2.0, 1.0),
    ("rt_local_shadows", 3.0, 1.0),
    ("shadow_grass_shadows", 2.0, 1.0),
    ("shadow_grass_shadows", 3.0, 1.0),
    ("subsurface_scatter_quality", 1.0, 0.0),
    ("subsurface_scatter_quality", 3.0, 2.0),
    ("decal_quality", 1.0, 0.0),
    ("decal_quality", 3.0, 2.0),
    ("imposter_quality", 1.0, 0.0),
    // Both are half the size of the sun's map, and only High is full size (0x328F660).
    ("shadow_alpha_shadow_quality", 3.0, 1.0),
    // The title clamps both to the range 0 to 1.
    ("directional_screen_space_shadow_quality", 2.0, 1.0),
    ("directional_screen_space_shadow_quality", 3.0, 1.0),
    ("world_height_shadow_quality", 2.0, 1.0),
    ("world_height_shadow_quality", 3.0, 1.0),
];

/// Each engine tweak on Series S, on Series X and PS5, and on PS5 Pro, under the names offered here.
/// From the title's own list for each console (`data/settings/presets.zmt`). What that list leaves out
/// comes from the constants set before it (0x5B37870). PS5 and Series X have the same levels.
pub const CONSOLE_LEVELS: &[(&str, [&str; 3])] = &[
    ("motion_blur_scale", ["1", "1", "1.5"]),
    ("motion_blur_limit", ["16", "16", "16"]),
    // The title's table (0x63DEFF8) is 1536, 1280, 2048 and 4096 texels, so Low is sharper than Medium.
    ("directional_shadow_quality", ["medium", "high", "low"]),
    ("global_illumination_quality", ["medium", "medium", "high"]),
    ("lighting_quality", ["medium", "medium", "medium"]),
    ("local_shadow_quality", ["low", "high", "low"]),
    ("mirror_quality", ["high", "high", "high"]),
    ("particle_quality", ["medium", "medium", "medium"]),
    ("reflection_quality", ["low", "low", "low"]),
    ("subsurface_scatter_quality", ["low", "low", "low"]),
    ("tessellation", ["low", "high", "high"]),
    ("alpha_transmission", ["medium", "medium", "medium"]),
    ("bvh_quality", ["low", "high", "ultra"]),
    ("damage_models_enabled", ["on", "on", "on"]),
    ("decal_quality", ["high", "high", "high"]),
    ("decoration_resolution_shift", ["1", "0", "0"]),
    ("deepsurface_quality", ["high", "high", "high"]),
    ("directional_screen_space_shadow_quality", ["0", "0", "0"]),
    ("hair_gpu_memory_budget", ["low", "high", "high"]),
    ("hair_simulation_quality", ["low", "high", "high"]),
    ("lod_scale", ["1", "1", "1"]),
    ("tex_lod_scale_global", ["1", "1", "1"]),
    ("tex_lod_scale_mat_high", ["0.25", "0.25", "0.25"]),
    ("tex_lod_scale_mat_med", ["0.5", "0.5", "0.5"]),
    ("tex_lod_scale_mat_low", ["1", "1", "1"]),
    ("tex_lod_scale_buildings", ["1", "1", "1"]),
    ("tex_lod_scale_objects", ["1", "1", "1"]),
    ("tex_lod_scale_hd", ["1", "1", "1"]),
    ("tex_lod_scale_orphan_hd", ["1", "1", "1"]),
    ("tex_lod_scale_lod", ["2", "2", "2"]),
    ("tex_lod_scale_slod1", ["4", "4", "4"]),
    ("tex_lod_scale_slod2", ["8", "8", "8"]),
    ("tex_lod_scale_slod3", ["16", "16", "16"]),
    ("tex_lod_scale_slod4", ["32", "32", "32"]),
    ("small_cull_threshold", ["1", "1", "1"]),
    ("max_tex_upgrades_per_frame", ["5", "5", "5"]),
    ("texture_streaming_quality", ["low", "medium", "medium"]),
    ("lens_flares_screen_res_div_exponent", ["2", "2", "2"]),
    ("ped_prop_max_texture_quality", ["ultra", "ultra", "ultra"]),
    ("rt_directional_shadows", ["low", "low", "medium"]),
    // Not a field of the title. Its programs for PS5 Pro read the texture of leaves and fences, the others do not.
    ("rt_directional_shadows_outlines", ["off", "off", "on"]),
    ("rt_local_shadows", ["low", "low", "medium"]),
    ("rt_lod_light_shadows", ["off", "off", "on"]),
    ("rt_dynamic_shadows", ["on", "on", "on"]),
    // Ultra is half size like Medium. Only High is full size (0x328F660).
    ("shadow_alpha_shadow_quality", ["low", "medium", "high"]),
    ("shadow_alpha_tinted_shadows", ["off", "on", "on"]),
    ("shadow_grass_shadows", ["low", "medium", "medium"]),
    ("shadow_particle_shadows", ["on", "on", "on"]),
    ("shadow_soft_shadows", ["high", "high", "high"]),
    ("tree_quality", ["low", "medium", "medium"]),
    ("tree_tessellation_enabled", ["off", "off", "off"]),
    ("imposter_quality", ["low", "low", "low"]),
    ("vehicle_lod_bias", ["0", "0", "0"]),
    ("vehicle_hd_count", ["0", "2", "2"]),
    ("volumetrics_lighting_quality", ["low", "medium", "medium"]),
    ("volumetrics_raymarch_resolution_unclamped", ["off", "off", "off"]),
    ("water_simulation_quality", ["medium", "high", "high"]),
    ("water_surface_wave_sim_quality", ["medium", "high", "high"]),
    ("water_tessellation_quality", ["low", "low", "low"]),
    ("world_height_shadow_quality", ["0", "0", "0"]),
    ("timecycle_quality", ["low", "medium", "medium"]),
    ("manual_mip_bias", ["-1.5", "0", "0"]),
];

pub fn console_levels(key: &str) -> Option<[&'static str; 3]> {
    CONSOLE_LEVELS.iter().find(|(k, _)| *k == key).map(|(_, levels)| *levels)
}

const BLUR_SCALE: &[Choice] = &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0)];
const BLUR_LIMIT: &[Choice] = &[c("4", 4.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("24", 24.0), c("32", 32.0)];
const DRAW_SCALE: &[Choice] = &[
    c("50%", 0.50), c("55%", 0.55), c("60%", 0.60), c("65%", 0.65), c("70%", 0.70), c("75%", 0.75), c("80%", 0.80), c("85%", 0.85),
    c("90%", 0.90), c("95%", 0.95), c("100%", 1.0), c("105%", 1.05), c("110%", 1.10), c("115%", 1.15), c("120%", 1.20), c("125%", 1.25),
    c("130%", 1.30), c("135%", 1.35), c("140%", 1.40), c("145%", 1.45), c("150%", 1.50),
];
// The overlay takes precedence over F6 through F8. Reserve F10 for menu recovery.
const PANEL_KEYS: &[Choice] = &[
    c("f1", 0x70 as f64),
    c("f2", 0x71 as f64),
    c("f3", 0x72 as f64),
    c("f4", 0x73 as f64),
    c("f5", 0x74 as f64),
    c("f6", 0x75 as f64),
    c("f7", 0x76 as f64),
    c("f8", 0x77 as f64),
    c("f9", 0x78 as f64),
    c("f11", 0x7A as f64),
    c("f12", 0x7B as f64),
    c("insert", 0x2D as f64),
    c("home", 0x24 as f64),
    c("end", 0x23 as f64),
    c("pageup", 0x21 as f64),
    c("pagedown", 0x22 as f64),
    c("pause", 0x13 as f64),
    c("scrolllock", 0x91 as f64),
    c("printscreen", 0x2C as f64),
    c("off", 0x00 as f64),
];
const PANEL_SCALES: &[Choice] = &[
    c("75%", 0.75), c("80%", 0.80), c("85%", 0.85), c("90%", 0.90), c("95%", 0.95), c("100%", 1.0),
    c("105%", 1.05), c("110%", 1.10), c("115%", 1.15), c("120%", 1.20), c("125%", 1.25),
];

/// `perf_alerts`, in the order the launcher and F10 offer them.
const PERF_ALERTS: &[Choice] = &[c("problems", 1.0), c("always", 2.0), c("off", 0.0)];

const STICK_SCALES: &[Choice] = &[
    c("25%", 0.25),
    c("50%", 0.50),
    c("60%", 0.60),
    c("70%", 0.70),
    c("80%", 0.80),
    c("90%", 0.90),
    c("100%", 1.0),
    c("110%", 1.10),
    c("120%", 1.20),
    c("130%", 1.30),
    c("140%", 1.40),
    c("150%", 1.50),
    c("175%", 1.75),
    c("200%", 2.0),
];
const STICK_CURVES: &[Choice] = &[c("linear", 0.0), c("quadratic", 1.0)];

const DENSITY_SCALE: &[Choice] = &[
    c("0%", 0.0), c("5%", 0.05), c("10%", 0.10), c("15%", 0.15), c("20%", 0.20), c("25%", 0.25), c("30%", 0.30), c("35%", 0.35),
    c("40%", 0.40), c("45%", 0.45), c("50%", 0.50), c("55%", 0.55), c("60%", 0.60), c("65%", 0.65), c("70%", 0.70), c("75%", 0.75),
    c("80%", 0.80), c("85%", 0.85), c("90%", 0.90), c("95%", 0.95), c("100%", 1.0), c("105%", 1.05), c("110%", 1.10), c("115%", 1.15),
    c("120%", 1.20), c("125%", 1.25), c("130%", 1.30), c("135%", 1.35), c("140%", 1.40), c("145%", 1.45), c("150%", 1.50),
];
/// Nits for the title's HDR peak brightness.
const HDR_PEAKS: &[Choice] = numbers![
    400, 500, 600, 700, 800, 900, 1000, 1100, 1200, 1300, 1400, 1500, 1600, 1700, 1800, 1900, 2000,
    2500, 3000, 4000,
];
/// The title's 0 to 100 HDR sliders, in steps of 5.
const HDR_LEVELS: &[Choice] = numbers![
    0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100,
];
/// Nits for the interface's white on an HDR10 output (BT.2408 puts it at 203).
const HDR_PAPER_WHITES: &[Choice] = numbers![80, 100, 120, 150, 180, 203, 250, 300, 400, 500];

/// Times the title's own limit of the pause menu map.
pub const MAP_ZOOMS: &[Choice] = &[
    c("1x", 1.0), c("1.1x", 1.1), c("1.2x", 1.2), c("1.3x", 1.3), c("1.4x", 1.4), c("1.5x", 1.5),
    c("1.6x", 1.6), c("1.7x", 1.7), c("1.8x", 1.8), c("1.9x", 1.9), c("2x", 2.0),
];

/// Every whole percent. The launcher's slider, F10 and settings.ini accept only these.
const PERCENT: &[Choice] = &[
    c("0%", 0.0), c("1%", 1.0), c("2%", 2.0), c("3%", 3.0), c("4%", 4.0), c("5%", 5.0), c("6%", 6.0), c("7%", 7.0), c("8%", 8.0), c("9%", 9.0),
    c("10%", 10.0), c("11%", 11.0), c("12%", 12.0), c("13%", 13.0), c("14%", 14.0), c("15%", 15.0), c("16%", 16.0), c("17%", 17.0), c("18%", 18.0), c("19%", 19.0),
    c("20%", 20.0), c("21%", 21.0), c("22%", 22.0), c("23%", 23.0), c("24%", 24.0), c("25%", 25.0), c("26%", 26.0), c("27%", 27.0), c("28%", 28.0), c("29%", 29.0),
    c("30%", 30.0), c("31%", 31.0), c("32%", 32.0), c("33%", 33.0), c("34%", 34.0), c("35%", 35.0), c("36%", 36.0), c("37%", 37.0), c("38%", 38.0), c("39%", 39.0),
    c("40%", 40.0), c("41%", 41.0), c("42%", 42.0), c("43%", 43.0), c("44%", 44.0), c("45%", 45.0), c("46%", 46.0), c("47%", 47.0), c("48%", 48.0), c("49%", 49.0),
    c("50%", 50.0), c("51%", 51.0), c("52%", 52.0), c("53%", 53.0), c("54%", 54.0), c("55%", 55.0), c("56%", 56.0), c("57%", 57.0), c("58%", 58.0), c("59%", 59.0),
    c("60%", 60.0), c("61%", 61.0), c("62%", 62.0), c("63%", 63.0), c("64%", 64.0), c("65%", 65.0), c("66%", 66.0), c("67%", 67.0), c("68%", 68.0), c("69%", 69.0),
    c("70%", 70.0), c("71%", 71.0), c("72%", 72.0), c("73%", 73.0), c("74%", 74.0), c("75%", 75.0), c("76%", 76.0), c("77%", 77.0), c("78%", 78.0), c("79%", 79.0),
    c("80%", 80.0), c("81%", 81.0), c("82%", 82.0), c("83%", 83.0), c("84%", 84.0), c("85%", 85.0), c("86%", 86.0), c("87%", 87.0), c("88%", 88.0), c("89%", 89.0),
    c("90%", 90.0), c("91%", 91.0), c("92%", 92.0), c("93%", 93.0), c("94%", 94.0), c("95%", 95.0), c("96%", 96.0), c("97%", 97.0), c("98%", 98.0), c("99%", 99.0),
    c("100%", 100.0),
];

const fn field(at: usize, kind: Kind) -> Target {
    Target::Field { at, kind }
}

const fn engine_field(
    key: &'static str,
    label: &'static str,
    about: &'static str,
    at: usize,
    kind: Kind,
    choices: &'static [Choice],
    when: When,
) -> Setting {
    Setting { key, page: Page::Engine, label, about, target: field(at, kind), choices, when, env: None }
}

/// Keys of `settings.ini` that only the F10 menu offers. The launcher leaves their lines alone.
pub const MENU_KEYS: &[&str] = &["panel_position", "menu_scale", "overlay_opacity"];

/// Every option: those of the file and the menu in their order there, and
/// the one given at the launch alone. Left out of the
/// title's graphics, advanced graphics and video parts: what the layer's
/// presentation decides on this host (adapter and output, the other
/// resolutions, refresh rate, the window, triple buffering) and, of the
/// HDR fields, whether HDR is on (the layer's `hdr` decides), the defaults
/// the title's own menu starts from, and the filmic switch (no effect on
/// the picture was measured) and the fields that nothing in 1.0.2.1 reads.
pub const SETTINGS: &[Setting] = &[
    Setting {
        key: "resolution",
        page: Page::Picture,
        label: "Resolution",
        about: "Output size the title renders at: its window, its back buffers and the targets sized from the output (the render size is a part of it).",
        // video.resolutionFullscreen: frame_settings_fill_device_cfg copies
        // it into the device config and takes the mode of that size from
        // the title's own fixed list ([`TITLE_SIZES`]; one not in it
        // becomes a listed one there, while the frame resets take the
        // setting as it is). rdev_init makes the window and the back
        // buffers at the config's size, once; nothing makes the back
        // buffers again for a changed size. For unlisted sizes,
        // `apps/larp` starts `larp-ultrawide`'s any-resolution
        // patches for them, which put the size in the list and give the
        // camera, the UI and the render pools its aspect.
        target: Target::OutputSize { width_at: 0x654, height_at: 0x658 },
        choices: &[
            c("5120x2160", size(5120, 2160)),
            c("5120x1440", size(5120, 1440)),
            c("3840x2400", size(3840, 2400)),
            c("3840x2160", size(3840, 2160)),
            c("3840x1600", size(3840, 1600)),
            c("3840x1080", size(3840, 1080)),
            c("3440x1440", size(3440, 1440)),
            c("2880x1920", size(2880, 1920)),
            c("2880x1800", size(2880, 1800)),
            c("2560x1600", size(2560, 1600)),
            c("2560x1440", size(2560, 1440)),
            c("2560x1080", size(2560, 1080)),
            c("2160x1440", size(2160, 1440)),
            c("1920x1200", size(1920, 1200)),
            c("1920x1080", size(1920, 1080)),
            c("1680x1050", size(1680, 1050)),
            c("1664x936", size(1664, 936)),
            c("1600x1200", size(1600, 1200)),
            c("1600x900", size(1600, 900)),
            c("1440x1080", size(1440, 1080)),
            c("1440x900", size(1440, 900)),
            c("1280x960", size(1280, 960)),
            c("1280x800", size(1280, 800)),
            c("1280x720", size(1280, 720)),
        ],
        when: When::Start("the title makes its window and back buffers at this size once, at start"),
        env: Some("LARP_RESOLUTION"),
    },
    Setting {
        key: "display_mode",
        page: Page::Picture,
        label: "Window mode",
        about: "Borderless: fills the whole monitor with Direct Flip and instant Alt+Tab (default). Windowed: standard movable window with a frame. Alt+Enter toggles while playing.",
        target: Target::DisplayMode,
        choices: &[c("borderless", 1.0), c("windowed", 0.0)],
        when: When::Now,
        env: Some("LARP_DISPLAY_MODE"),
    },
    Setting {
        key: "hdr",
        page: Page::Picture,
        label: "HDR10",
        about: "HDR10 output (BT.2020 PQ). Requires Windows HDR turned on for your display; falls back cleanly to SDR otherwise.",
        target: Target::Hdr,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Start("the title queries HDR capability once at startup"),
        env: Some("LARP_HDR"),
    },
    // The title's HDR fields, in its graphics part beside gamma: the
    // hdrPeakBrightness, hdrBlackLevels and hdrIntensity of its
    // settings.xml. Written into a live block they change nothing; the
    // title takes them at its settings manager's apply. Their effect was
    // measured on HDR10 captures (Game Bar, scRGB in nits) of one scene,
    // switching through F10 a few seconds apart, as below.
    Setting {
        key: "hdr_peak_brightness",
        page: Page::Picture,
        label: "HDR peak brightness",
        about: "Brightest highlights in HDR, in nits. Set it to your display's peak brightness. The game's default is 1000.",
        // graphics.hdrPeakBrightness (the title's default,
        // hdrPeakBrightnessGameDefaultNits, is 1000): the brightest pixel
        // went to about 450, 1050 and 1950 nits at 400, 1000 and 2000,
        // the 99th percentile to 240, 370 and 480, while the median
        // stayed near 50.
        target: field(0x484, Kind::U32),
        choices: HDR_PEAKS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "hdr_black_level",
        page: Page::Picture,
        label: "HDR black level",
        about: "How dark the shadows get in HDR. Lower gives deeper blacks. The game's default is 50.",
        // graphics.hdrBlackLevels: the darkest pixel went to about 0.21,
        // 0.34 and 1.1 nits at 0, 50 and 100, the 0.1th percentile to
        // 0.59, 0.75 and 1.37; the brighter pixels stayed.
        target: field(0x488, Kind::U32),
        choices: HDR_LEVELS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "hdr_brightness",
        page: Page::Picture,
        label: "HDR brightness",
        about: "Overall brightness of the picture in HDR. Highlights stay under the peak brightness. The game's default is 50.",
        // graphics.hdrIntensity: the median went to about 9, 55 and 91
        // nits at 0, 50 and 100; the brightest pixel stayed under the
        // peak brightness (about 1020 nits at 100 with a 1000 peak).
        target: field(0x474, Kind::U32),
        choices: HDR_LEVELS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "hdr_paper_white",
        page: Page::Picture,
        label: "HDR HUD brightness",
        about: "Brightness of the HUD, the game's menus and the performance and settings overlays in HDR, in nits. The default is 150.",
        target: Target::HdrPaperWhite,
        choices: HDR_PAPER_WHITES,
        when: When::Now,
        env: Some("LARP_HDR_PAPER_WHITE"),
    },
    Setting {
        key: "frame_rate",
        page: Page::Picture,
        label: "Frame-rate cap",
        about: "Frames a second the title aims for: the frame interval it asks for and the least step of its game clock.",
        // video.frameRateLimit: frame_settings_apply_display_q makes the
        // target interval and the game timer's least step from it at
        // every apply.
        target: field(0x660, Kind::U32),
        choices: &[c("20", 20.0), c("30", 30.0), c("40", 40.0), c("60", 60.0), c("120", 120.0)],
        when: When::Now,
        env: Some("LARP_FRAME_RATE"),
    },
    Setting {
        key: "frame_pacing",
        page: Page::Picture,
        label: "Smooth frame pacing",
        about: "Keeps frames evenly spaced when the game runs below the frame rate limit. May add a little input delay.",
        target: Target::FramePacing,
        choices: SWITCH,
        when: When::Now,
        env: Some("LARP_FRAME_PACING"),
    },
    Setting {
        key: "upscaler",
        page: Page::Picture,
        label: "Upscaler",
        about: "Game Default (TAAU) uses the game's upscaler. At 1920x1080 it renders at 1280x720. Select DLSS, FSR or XeSS to change the render scale.",
        target: Target::Upscaler,
        choices: &[c("off", 0.0), c("dlss", 1.0), c("fsr", 2.0), c("xess", 3.0)],
        when: When::Reset,
        env: Some("LARP_UPSCALER"),
    },
    Setting {
        key: "upscaler_mode",
        page: Page::Picture,
        label: "Upscaler mode",
        about: "Ultra Quality is the default (1472x832 at 1920x1080). Native DLAA on Series S is experimental up to 2560x1440.",
        target: Target::UpscalerScale,
        choices: &[
            c("native", 1.0),
            c("ultra quality", 0.77),
            c("quality", 2.0 / 3.0),
            c("balanced", 0.58),
            c("performance", 0.5),
            c("ultra performance", 1.0 / 3.0),
        ],
        when: When::Reset,
        env: Some("LARP_UPSCALER_SCALE"),
    },
    Setting {
        key: "upscaler_sharpening",
        page: Page::Picture,
        label: "Upscaler sharpening",
        about: "Sharpening strength for the upscaled picture (off to 1.0): RCAS or NIS with DLSS and FSR, CAS with DLSS only.",
        target: Target::Sharpening,
        choices: &[
            c("off", 0.0),
            c("0.1", 0.1),
            c("0.2", 0.2),
            c("0.3", 0.3),
            c("0.4", 0.4),
            c("0.5", 0.5),
            c("0.6", 0.6),
            c("0.7", 0.7),
            c("0.8", 0.8),
            c("0.9", 0.9),
            c("1", 1.0),
        ],
        when: When::Now,
        env: Some("LARP_SHARPENING"),
    },
    Setting {
        key: "upscaler_sharpener",
        page: Page::Picture,
        label: "Sharpening filter",
        about: "RCAS (default) or NIS with DLSS and FSR. CAS requires DLSS. Switches live.",
        target: Target::Sharpener,
        choices: &[c("rcas", 0.0), c("cas", 1.0), c("nis", 2.0)],
        when: When::Now,
        env: Some("LARP_SHARPENER"),
    },
    Setting {
        key: "ray_reconstruction",
        page: Page::Picture,
        label: "Ray Reconstruction",
        about: "Use DLSS to denoise ray-traced reflections and shadows. Requires nvngx_dlssd.dll. The title's spatial filters are configured at startup.",
        target: Target::RayReconstruction,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Now,
        env: Some("LARP_RR"),
    },
    Setting {
        key: "raw_reflections",
        page: Page::Picture,
        label: "Raw reflections",
        about: "Sharper, fuller reflections, traced at full detail at every quality level: the title hands them on unfiltered and Ray Reconstruction cleans them. Costs GPU time. Needs DLSS with ray_reconstruction on at the start; both stay on while they run.",
        target: Target::RawReflections,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Start("the title is patched for it at the start"),
        env: Some("LARP_RR_RAW"),
    },
    Setting {
        key: "neural_rendering",
        page: Page::Picture,
        label: "Neural Rendering (DLSS 5)",
        about: "Off by default. Native Windows + upscaler. Get Runtimes in System. RTX 50 uses NVIDIA-signed NGX. RTX 20/30/40 uses hash-pinned openNR.",
        target: Target::NeuralRendering,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "neural_rendering_scale",
        page: Page::Picture,
        label: "Neural Rendering resolution",
        about: "Sets the model resolution. Lower settings reduce GPU work and fine detail. The display resolution stays the same.",
        target: Target::NeuralRenderingScale,
        choices: &[c("100%", 1.0), c("75%", 0.75), c("50%", 0.5), c("25%", 0.25)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "neural_rendering_passes",
        page: Page::Picture,
        label: "Neural Rendering passes",
        about: "Extra passes cost GPU time and VRAM. Cards with 8 GB or low available memory run at 1x even when you choose 2x or 3x.",
        target: Target::NeuralRenderingPasses,
        choices: &[c("1x", 1.0), c("2x", 2.0), c("3x", 3.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "neural_rendering_style",
        page: Page::Picture,
        label: "Neural Rendering style",
        about: "Natural keeps the game's exposure and colors. Standard and cinematic add stronger contrast and shadow darkening.",
        target: Target::NeuralRenderingStyle,
        choices: &[c("natural", 1.0), c("standard", 0.0), c("cinematic", 2.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "neural_rendering_strength",
        page: Page::Picture,
        label: "Neural Rendering strength",
        about: "Blends the neural picture with the game's own picture in linear light. Lower values keep more of the original lighting.",
        target: Target::NeuralRenderingStrength,
        choices: &[c("100%", 1.0), c("80%", 0.8), c("60%", 0.6), c("40%", 0.4), c("20%", 0.2)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "neural_rendering_detail",
        page: Page::Picture,
        label: "Neural Rendering detail",
        about: "Fine surface detail and micro-contrast added by DLSS 5. Lower values reduce sharpening without lowering resolution.",
        target: Target::NeuralRenderingDetail,
        choices: &[c("100%", 1.0), c("75%", 0.75), c("50%", 0.5), c("25%", 0.25), c("0%", 0.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "neural_rendering_local_tone",
        page: Page::Picture,
        label: "Neural Rendering local tone",
        about: "Local contrast and tone mapping strength applied by DLSS 5 (default 0%). Updates live without recreating the model.",
        target: Target::NeuralRenderingLocalTone,
        choices: &[c("0%", 0.0), c("25%", 0.25), c("50%", 0.5), c("75%", 0.75), c("100%", 1.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "neural_rendering_skin_detail",
        page: Page::Picture,
        label: "Neural Rendering skin detail",
        about: "Detail strength on character skin: Auto follows the model default, or set 0% to 100% live without recreating the model.",
        target: Target::NeuralRenderingSkinDetail,
        choices: &[c("auto", -1.0), c("0%", 0.0), c("25%", 0.25), c("50%", 0.5), c("75%", 0.75), c("100%", 1.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "neural_rendering_auto_mask",
        page: Page::Picture,
        label: "Neural Rendering auto mask",
        about: "Lets DLSS 5 automatically mask characters and foreground elements (default on). Updates live.",
        target: Target::NeuralRenderingAutoMask,
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "neural_rendering_preset",
        page: Page::Picture,
        label: "Neural Rendering preset",
        about: "Model variant: Auto lets the driver choose, A is the main model, and B is the lighter, faster model.",
        target: Target::NeuralRenderingPreset,
        choices: &[c("auto", 0.0), c("A", 1.0), c("B", 2.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "frame_generation",
        page: Page::Picture,
        label: "Frame generation",
        about: "Pictures generated between the title's frames: one, two or three to each (2x to 4x; FSR is 2x; XeSS is 2x on NVIDIA/AMD and up to 4x on Intel Arc). Needs DLSS, FSR or XeSS upscaling.",
        target: Target::FrameGeneration,
        choices: &[c("off", 0.0), c("2x", 1.0), c("3x", 2.0), c("4x", 3.0)],
        when: When::Now,
        env: Some("LARP_FRAME_GENERATION"),
    },
    Setting {
        key: "frame_generator",
        page: Page::Picture,
        label: "Frame generator",
        about: "What generates the pictures between the title's frames: NVIDIA DLSS frame generation (Streamline; RTX 40/50 or MFG-Unlocker), AMD FSR (2x on any card), or Intel XeSS (2x on NVIDIA/AMD, 2x-4x on Intel Arc; libxess_fg.dll + libxell.dll in xess\\ beside octumbra.exe; takes effect on restart).",
        target: Target::FrameGenerator,
        choices: &[c("dlss", 1.0), c("fsr", 2.0), c("xess", 3.0)],
        when: When::Now,
        env: Some("LARP_FRAME_GENERATOR"),
    },
    Setting {
        key: "reflex",
        page: Page::Picture,
        label: "NVIDIA Reflex",
        about: "The driver starts each frame's game tick as late as the card can take the frame, so what the pad does shows sooner. Boost also holds the card at its highest clock. NVIDIA cards.",
        target: Target::Reflex,
        choices: &[c("off", 0.0), c("on", 1.0), c("boost", 2.0)],
        when: When::Now,
        env: Some("LARP_REFLEX"),
    },
    Setting {
        key: "frame_warp",
        page: Page::Picture,
        label: "Reflex 2 Frame Warp",
        about: "Experimental. Warps the 3D view to your aim. RTX, nvngx_latewarp.dll and an upscaler. Alone or with DLSS FG, not FSR/XeSS FG. Off by default.",
        target: Target::FrameWarp,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "frame_warp_reach",
        page: Page::Picture,
        label: "Frame Warp reach",
        about: "Degrees Frame Warp may turn a frame (less in 3rd person, vehicles, low FPS). Above 1.9 leaves NGX's cleanest kernel: more edge smear.",
        target: Target::FrameWarpReach,
        choices: &[c("1.0", 1.0), c("1.5", 1.5), c("1.9", 1.9), c("2.5", 2.5), c("3.0", 3.0), c("4.0", 4.0)],
        when: When::Now,
        env: Some("LARP_FRAME_WARP_MAX_DEG"),
    },
    Setting {
        key: "texture_detail",
        page: Page::Picture,
        label: "Texture detail",
        about: "Streamed textures one or two levels coarser than the title asks for, at every distance: each level down takes about three quarters off the nearest textures' memory on the card. For a card whose memory fills (the VRAM row of the performance overlay).",
        target: Target::TextureDetail,
        choices: &[c("full", 0.0), c("1 level down", 1.0), c("2 levels down", 2.0)],
        when: When::Now,
        env: Some("LARP_TEXTURE_DETAIL"),
    },
    Setting {
        key: "texture_cut",
        page: Page::Picture,
        label: "When VRAM runs short",
        about: "Protect near keeps close textures sharp. Cut all lowers textures at all distances and uses less VRAM. Custom follows the five settings below it.",
        target: Target::TextureCutMode,
        choices: &[c("protect near", 0.0), c("cut all", 1.0), c("custom", 2.0)],
        when: When::Now,
        env: Some("LARP_TEXTURE_CUT"),
    },
    Setting {
        key: "texture_cut_nearest",
        page: Page::Picture,
        label: "Nearest textures",
        about: "Up to about 5 to 15 m away. It differs by object and can be much farther. Counts only with texture_cut = custom.",
        target: Target::TextureCut(TextureGroup::Nearest),
        choices: &[c("standard", 0.0), c("never cut", 2.0)],
        when: When::Now,
        env: Some("LARP_TEXTURE_CUT_NEAREST"),
    },
    Setting {
        key: "texture_cut_near",
        page: Page::Picture,
        label: "Near textures",
        about: "Up to about 8 to 24 m away. It differs by object and can be much farther. Counts only with texture_cut = custom.",
        target: Target::TextureCut(TextureGroup::Near),
        choices: &[c("standard", 0.0), c("never cut", 2.0)],
        when: When::Now,
        env: Some("LARP_TEXTURE_CUT_NEAR"),
    },
    Setting {
        key: "texture_cut_middle",
        page: Page::Picture,
        label: "Middle textures",
        about: "Up to about 10 to 30 m away. It differs by object and can be much farther. Counts only with texture_cut = custom.",
        target: Target::TextureCut(TextureGroup::Middle),
        choices: &[c("standard", 0.0), c("cut later", 1.0), c("cut once", 3.0), c("never cut", 2.0)],
        when: When::Now,
        env: Some("LARP_TEXTURE_CUT_MIDDLE"),
    },
    Setting {
        key: "texture_cut_farther",
        page: Page::Picture,
        label: "Farther textures",
        about: "Up to about 15 to 40 m away. It differs by object and can be much farther. Counts only with texture_cut = custom.",
        target: Target::TextureCut(TextureGroup::Farther),
        choices: &[c("standard", 0.0), c("cut later", 1.0), c("never cut", 2.0)],
        when: When::Now,
        env: Some("LARP_TEXTURE_CUT_FARTHER"),
    },
    Setting {
        key: "texture_cut_far",
        page: Page::Picture,
        label: "Far textures",
        about: "Up to about 20 to 55 m away. It differs by object and can be much farther. Counts only with texture_cut = custom.",
        target: Target::TextureCut(TextureGroup::Far),
        choices: &[c("standard", 0.0), c("never cut", 2.0)],
        when: When::Now,
        env: Some("LARP_TEXTURE_CUT_FAR"),
    },
    Setting {
        key: "texture_sharpness",
        page: Page::Picture,
        label: "Texture sharpness",
        about: "Sharp keeps fine texture detail when upscaling, as the title asks. Soft is one level softer, for grating or fabric that shimmers. Off looks blurry.",
        target: Target::TextureSharpness,
        choices: &[c("sharp", 0.0), c("soft", 1.0), c("off", 2.0)],
        when: When::Start("the title's samplers are made with it once, at start"),
        env: Some("LARP_SECONDARY_MIP_BIAS"),
    },
    Setting {
        key: "anisotropic_filtering",
        page: Page::Picture,
        label: "16x anisotropic filtering",
        about: "Keeps roads, floors and walls sharp when seen at a low angle. Off uses the title's own, lower levels. A change prepares some pipelines again.",
        target: Target::AnisotropicFiltering,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Start("the title's samplers and pipelines are made with it"),
        env: Some("LARP_ANISO_16"),
    },
    Setting {
        key: "faster_startup",
        page: Page::Picture,
        label: "Faster startup",
        about: "Skips the camera flight between loading a save and playing.",
        target: Target::FasterStartup,
        choices: SWITCH,
        when: When::Start("the title's code is hooked for it once, before it runs"),
        env: Some("LARP_FASTER_STARTUP"),
    },
    Setting {
        key: "map_zoom_out",
        page: Page::Picture,
        label: "Max map zoom out",
        about: "How much farther the pause menu map zooms out. 1x is the title's own limit.",
        target: Target::MapZoomOut,
        choices: MAP_ZOOMS,
        when: When::Start("the title's code is hooked for it once, before it runs"),
        env: Some("LARP_MAP_ZOOM_OUT"),
    },
    Setting {
        key: "map_zoom_in",
        page: Page::Picture,
        label: "Max map zoom in",
        about: "How much closer the pause menu map zooms in. 1x is the title's own limit.",
        target: Target::MapZoomIn,
        choices: MAP_ZOOMS,
        when: When::Start("the title's code is hooked for it once, before it runs"),
        env: Some("LARP_MAP_ZOOM_IN"),
    },
    Setting {
        key: "small_geometry_blocks",
        page: Page::Picture,
        label: "Smaller 3D model blocks",
        about: "Can save video memory. May add stutter while driving.",
        target: Target::SmallGeometryBlocks,
        choices: SWITCH,
        when: When::Start("the size is chosen once, with the first 3D models"),
        env: Some("LARP_SMALL_GEOMETRY_BLOCKS"),
    },
    Setting {
        key: "depth_of_field",
        page: Page::Picture,
        label: "Depth of field",
        about: "Experimental. Off: no depth-of-field blur, everything stays in focus.",
        target: Target::DepthOfField,
        choices: SWITCH,
        when: When::Start("the title's shaders are translated with it once, at start"),
        env: Some("LARP_DEPTH_OF_FIELD"),
    },
    Setting {
        key: "fog_smoothing",
        page: Page::Picture,
        label: "Smoother fog and clouds",
        about: "Removes the grain from fog, clouds and light shafts.",
        target: Target::FogSmoothing,
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "rt_local_shadows_smoothing",
        page: Page::Picture,
        label: "Smoother ray-traced local shadows",
        about: "Reduces the grain in ray-traced local shadows. Has no effect while Ray-traced local shadows is set to Low.",
        target: Target::LampShadowSmoothing,
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "directional_shadows_smoothing",
        page: Page::Picture,
        label: "Smoother sun shadows",
        about: "Reduces the noise at the edges of sun shadows.",
        target: Target::SunShadowSmoothing,
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "first_person",
        page: Page::Picture,
        label: "First-person view",
        about: "Shows the character's view everywhere or only in vehicles. Game build 1.0.2.1 only.",
        target: Target::FirstPerson,
        choices: &[c("off", 0.0), c("on", 1.0), c("vehicles", 2.0)],
        when: When::Now,
        env: Some("LARP_FIRST_PERSON"),
    },
    Setting {
        key: "first_person_fov",
        page: Page::Picture,
        label: "First-person FOV",
        about: "Base horizontal field of view at 16:9. Zoom still works.",
        target: Target::FirstPersonFov,
        choices: numbers![
            70, 71, 72, 73, 74, 75, 76, 77, 78, 79,
            80, 81, 82, 83, 84, 85, 86, 87, 88, 89,
            90, 91, 92, 93, 94, 95, 96, 97, 98, 99,
            100, 101, 102, 103, 104, 105, 106, 107, 108, 109,
            110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120,
        ],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "yellow_tint",
        page: Page::Picture,
        label: "Yellow tint",
        about: "Yellow cast of the picture. 100% is the original look, 0% removes the most.",
        target: Target::YellowTint,
        choices: PERCENT,
        when: When::Now,
        env: Some("LARP_YELLOW_TINT"),
    },
    Setting {
        key: "bloom",
        page: Page::Picture,
        label: "Bloom",
        about: "Glow around bright lights and surfaces.",
        target: Target::EffectStrength(EffectStrength::Bloom),
        choices: PERCENT,
        when: When::Now,
        env: Some("LARP_BLOOM"),
    },
    Setting {
        key: "lens_flares",
        page: Page::Picture,
        label: "Lens flares",
        about: "Flares, stars and streaks around bright lights, such as lamps and the sun.",
        target: Target::EffectStrength(EffectStrength::LensFlares),
        choices: PERCENT,
        when: When::Now,
        env: Some("LARP_LENS_FLARES"),
    },
    Setting {
        key: "dark_edges",
        page: Page::Picture,
        label: "Dark screen edges",
        about: "Shades the picture toward its edges, mostly at the top. Visible in most scenes.",
        target: Target::EffectStrength(EffectStrength::DarkEdges),
        choices: PERCENT,
        when: When::Now,
        env: Some("LARP_DARK_EDGES"),
    },
    Setting {
        key: "vignette",
        page: Page::Picture,
        label: "Vignette",
        about: "Darkens the corners in some scenes. Usually off in normal play.",
        target: Target::EffectStrength(EffectStrength::Vignette),
        choices: PERCENT,
        when: When::Now,
        env: Some("LARP_VIGNETTE"),
    },
    Setting {
        key: "aim_vignette",
        page: Page::Picture,
        label: "Aim and speed vignette",
        about: "Darkens the corners while you aim or drive fast.",
        target: Target::EffectStrength(EffectStrength::AimVignette),
        choices: PERCENT,
        when: When::Now,
        env: Some("LARP_AIM_VIGNETTE"),
    },
    Setting {
        key: "heat_haze",
        page: Page::Picture,
        label: "Heat haze",
        about: "Shimmer above hot roads and engines.",
        target: Target::EffectStrength(EffectStrength::HeatHaze),
        choices: PERCENT,
        when: When::Now,
        env: Some("LARP_HEAT_HAZE"),
    },
    Setting {
        key: "film_grain",
        page: Page::Picture,
        label: "Film grain",
        about: "Fine noise over the picture, like on film. Only some scenes and effects use it. Usually off in normal play.",
        target: Target::EffectStrength(EffectStrength::FilmGrain),
        choices: PERCENT,
        when: When::Now,
        env: Some("LARP_FILM_GRAIN"),
    },
    Setting {
        key: "lens_distortion",
        page: Page::Picture,
        label: "Lens distortion",
        about: "Color fringes and bent edges, like from a camera lens. Only some scenes and effects use them. Usually off in normal play.",
        target: Target::EffectStrength(EffectStrength::LensDistortion),
        choices: PERCENT,
        when: When::Now,
        env: Some("LARP_LENS_DISTORTION"),
    },
    Setting {
        key: "draw_scale",
        page: Page::Picture,
        label: "Draw distance scale",
        about: "Scales object detail distance and raises small-object culling below 100% to cut CPU draw calls live.",
        target: Target::DrawScale,
        choices: DRAW_SCALE,
        when: When::Now,
        env: Some("LARP_DRAW_SCALE"),
    },
    Setting {
        key: "crowd_density",
        page: Page::Picture,
        label: "Crowd density",
        about: "Scales ambient pedestrian and scenario spawn density live (0% to 150%) to cut CPU AI and draw load (1.0.2.1).",
        target: Target::CrowdDensity,
        choices: DENSITY_SCALE,
        when: When::Now,
        env: Some("LARP_CROWD_DENSITY"),
    },
    Setting {
        key: "traffic_density",
        page: Page::Picture,
        label: "Traffic density",
        about: "Scales road and parked vehicle spawn density live (0% to 150%) to cut CPU simulation and draw load (1.0.2.1).",
        target: Target::TrafficDensity,
        choices: DENSITY_SCALE,
        when: When::Now,
        env: Some("LARP_TRAFFIC_DENSITY"),
    },
    Setting {
        key: "scaling_mode",
        page: Page::Picture,
        label: "Render scale (title's)",
        about: "The title's own render size as a part of the output size; while DLSS or FSR upscales its size is used instead.",
        // advancedGraphics.scalingMode: frame_render_ratio_by_mode_q.
        target: field(0x594, Kind::I32),
        choices: &[
            c("1/1", 0.0),
            c("1/2", 1.0),
            c("2/3", 2.0),
            c("3/4", 3.0),
            c("4/5", 4.0),
            c("5/6", 5.0),
            c("7/8", 6.0),
            c("9/10", 7.0),
            c("11/12", 8.0),
            c("14/15", 9.0),
            c("29/30", 10.0),
        ],
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "taa",
        page: Page::Picture,
        label: "Temporal anti-aliasing",
        about: "The title's temporal anti-aliasing: 0 turns it off, above 0 on (1 is the title's default).",
        // graphics.taa: frame_settings_apply_sharpen_taa_fsr (> 0, == 1).
        target: field(0x4CC, Kind::I32),
        choices: &[c("0", 0.0), c("1", 1.0), c("2", 2.0)],
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "motion_blur_strength",
        page: Page::Picture,
        label: "Motion blur strength",
        about: "The same slider as in the game's own settings, from 0 to 10. 0 turns motion blur off. A change on either side shows on the other.",
        // The switch at 0x56C is no setting here: it stays on, as a change of it needs a frame reset. At 0 the title
        // leaves out the same passes (+0x88dca0).
        // Copied to +0xa9450dc at every apply of the settings manager's, and from there into each frame's strength.
        target: field(0x13C, Kind::U32),
        choices: &[
            c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("5", 5.0), c("6", 6.0), c("7", 7.0),
            c("8", 8.0), c("9", 9.0), c("10", 10.0),
        ],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "gamma",
        page: Page::Picture,
        label: "Gamma",
        about: "The picture's gamma, 2.4 at the title's default of 15 (gamma x 0.0533 + 1.6).",
        // graphics.gamma: frame_render_settings_init_q at the renderer's
        // start, and frame_settings_listener_gamma_q, a listener of the
        // settings manager's, at every apply that changes it.
        target: field(0x490, Kind::U32),
        choices: &[
            c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("5", 5.0), c("6", 6.0), c("7", 7.0),
            c("8", 8.0), c("9", 9.0), c("10", 10.0), c("11", 11.0), c("12", 12.0), c("13", 13.0), c("14", 14.0),
            c("15", 15.0), c("16", 16.0), c("17", 17.0), c("18", 18.0), c("19", 19.0), c("20", 20.0), c("21", 21.0),
            c("22", 22.0), c("23", 23.0), c("24", 24.0), c("25", 25.0), c("26", 26.0), c("27", 27.0), c("28", 28.0),
            c("29", 29.0), c("30", 30.0),
        ],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "sync_interval",
        page: Page::Picture,
        label: "Sync interval",
        about: "Display refreshes a frame; it sets the frame rate only while the frame-rate cap is 0.",
        // video.vSync: frame_settings_target_fps.
        target: field(0x664, Kind::U32),
        choices: &[c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0)],
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "rain_fix",
        page: Page::Picture,
        label: "Rain Fix override (F10)",
        about: "Default follows the launcher. On or Off overrides it immediately. Missions and cutscenes keep their own rain.",
        target: Target::RainFix,
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "menu_key",
        page: Page::Picture,
        label: "Settings menu key",
        about: "Open or close settings. Reset to restore F10.",
        target: Target::PanelKey("f10"),
        choices: &[PANEL_KEYS[0], PANEL_KEYS[1], PANEL_KEYS[2], PANEL_KEYS[3], c("f10", 121.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "first_person_key",
        page: Page::Picture,
        label: "First-person key",
        about: "Choose Off to free F7 for another action.",
        target: Target::PanelKey("f7"),
        choices: &[c("f7", 118.0), c("off", 0.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "perf_overlay",
        page: Page::Picture,
        label: "Performance overlay",
        about: "Show a compact frame rate display or detailed performance statistics.",
        target: Target::PerfOverlay,
        choices: &[c("off", 0.0), c("simple", 1.0), c("full", 2.0)],
        when: When::Now,
        env: Some("LARP_PERF_OVERLAY"),
    },
    Setting {
        key: "panel_scale",
        page: Page::Picture,
        label: "Performance overlay size",
        about: "Resize the performance overlay and its text. Large sizes shrink to fit the screen.",
        target: Target::PanelScale,
        choices: PANEL_SCALES,
        when: When::Now,
        env: Some("LARP_PANEL_SCALE"),
    },
    Setting {
        key: "panel_key",
        page: Page::Picture,
        label: "Performance overlay key",
        about: "Cycle the performance overlay between Off, Simple and Full. Choose Off to disable the shortcut.",
        target: Target::PanelKey("f9"),
        choices: PANEL_KEYS,
        when: When::Now,
        env: Some("LARP_PANEL_KEY"),
    },
    Setting {
        key: "perf_alerts",
        page: Page::Picture,
        label: "Perf Alerts",
        about: "Problems warns only when VRAM, memory or shader compiling hurts FPS (F11 hides it). Always shows what limits FPS at the top. Off: none.",
        target: Target::PerfAlerts,
        choices: PERF_ALERTS,
        when: When::Now,
        env: None,
    },



    Setting {
        key: "left_stick_sensitivity",
        page: Page::Picture,
        label: "Left stick sensitivity",
        about: "Controller only. Below 100%, a full push reduces movement and steering.",
        target: Target::StickSensitivity(Stick::Left),
        choices: STICK_SCALES,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "left_stick_curve",
        page: Page::Picture,
        label: "Left stick curve",
        about: "Controller only. Quadratic softens small moves and keeps the full push.",
        target: Target::StickCurve(Stick::Left),
        choices: STICK_CURVES,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "right_stick_sensitivity",
        page: Page::Picture,
        label: "Right stick sensitivity",
        about: "Controller only. Below 100%, a full push turns the camera more slowly.",
        target: Target::StickSensitivity(Stick::Right),
        choices: STICK_SCALES,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "right_stick_curve",
        page: Page::Picture,
        label: "Right stick curve",
        about: "Controller only. Quadratic softens small moves and keeps the full push.",
        target: Target::StickCurve(Stick::Right),
        choices: STICK_CURVES,
        when: When::Now,
        env: None,
    },
    // advancedGraphics.motionBlurScale and motionBlurLimit: read every frame by frame_settings_apply_motion_blur.
    engine_field("motion_blur_scale", "Motion blur scale", "Strength of the motion blur, a factor on its length.", 0x574, Kind::F32, BLUR_SCALE, When::Now),
    engine_field("motion_blur_limit", "Motion blur limit", "The longest streak the motion blur can make.", 0x570, Kind::F32, BLUR_LIMIT, When::Now),
    engine_field("directional_shadow_quality", "Sun shadow quality", "Quality of the sun's shadows.", 0x4a0, Kind::I32, QUALITY, When::Reset),
    engine_field("global_illumination_quality", "Global illumination quality", "Quality of the global illumination.", 0x4a8, Kind::I32, QUALITY, When::Reset),
    engine_field("lighting_quality", "Lighting quality", "Quality of the lighting.", 0x4b4, Kind::I32, UP_TO_MEDIUM, When::Now),
    engine_field("local_shadow_quality", "Local shadow quality", "Quality of the shadows of local lights.", 0x4b8, Kind::I32, QUALITY, When::Reset),
    engine_field("mirror_quality", "Mirror quality", "Quality of mirror reflections.", 0x4bc, Kind::I32, QUALITY, When::Reset),
    engine_field("particle_quality", "Particle quality", "Quality of particles.", 0x4c0, Kind::I32, QUALITY, When::Now),
    engine_field("reflection_quality", "Reflection quality", "Quality of reflections.", 0x4c4, Kind::I32, UP_TO_MEDIUM, When::Start("a crash was reported after changing reflections during play")),
    engine_field("subsurface_scatter_quality", "Subsurface scattering", "Quality of subsurface scattering (skin and the like).", 0x4c8, Kind::I32, LOW_OR_HIGH, When::Reset),
    engine_field("tessellation", "Tessellation", "Tessellation level.", 0x4d0, Kind::I32, QUALITY, When::Now),
    engine_field("alpha_transmission", "Light through thin surfaces", "Quality of light through thin surfaces (leaves, cloth).", 0x4f4, Kind::I32, UP_TO_MEDIUM, When::Now),
    engine_field("bvh_quality", "Ray-tracing structure quality", "Quality of the ray-tracing structures.", 0x4f8, Kind::I32, QUALITY, When::Now),
    engine_field("damage_models_enabled", "Damage models", "Damage models of vehicles and objects.", 0x4fc, Kind::Bool, SWITCH, When::Now),
    engine_field("decal_quality", "Decal quality", "Quality of decals.", 0x500, Kind::I32, LOW_OR_HIGH, When::Now),
    engine_field("decoration_resolution_shift", "Decoration texture shift", "Resolution of decoration textures, as a power-of-two shift down.", 0x504, Kind::I32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Reset),
    engine_field("deepsurface_quality", "Deep surface quality", "Quality of deep surfaces (snow, mud, sand that deforms).", 0x508, Kind::I32, QUALITY, When::Reset),
    engine_field("directional_screen_space_shadow_quality", "Sun screen-space shadows", "Quality of the sun's screen-space shadows.", 0x50c, Kind::F32, &[c("0", 0.0), c("1", 1.0)], When::Now),
    engine_field("hair_gpu_memory_budget", "Hair memory budget", "Memory budget of hair on the card.", 0x51c, Kind::I32, QUALITY, When::Start("the title sizes its hair buffers with it when it makes its renderer")),
    engine_field("hair_simulation_quality", "Hair simulation quality", "Quality of the hair simulation.", 0x520, Kind::I32, QUALITY, When::Now),
    engine_field("lod_scale", "Object detail distance", "Distance scale of object detail.", 0x524, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    engine_field("tex_lod_scale_global", "Texture distance", "How far away textures keep their detail. Also scales all rows below.", 0x528, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    engine_field("tex_lod_scale_mat_high", "Texture distance, full detail", "Up to this distance, textures keep full detail.", 0x52c, Kind::F32, &[c("0.0625", 0.0625), c("0.125", 0.125), c("0.1875", 0.1875), c("0.25", 0.25), c("0.375", 0.375), c("0.5", 0.5), c("1", 1.0)], When::Now),
    engine_field("tex_lod_scale_mat_med", "Texture distance, medium detail", "Up to this distance, textures keep one level less.", 0x530, Kind::F32, &[c("0.125", 0.125), c("0.25", 0.25), c("0.375", 0.375), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("2", 2.0)], When::Now),
    engine_field("tex_lod_scale_mat_low", "Texture distance, low detail", "Up to this distance, textures keep two levels less. Beyond it they are at their lowest.", 0x534, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    engine_field("tex_lod_scale_buildings", "Texture distance, buildings", "How far away buildings keep their texture detail.", 0x538, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    engine_field("tex_lod_scale_objects", "Texture distance, objects", "How far away objects keep their texture detail.", 0x53c, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    engine_field("tex_lod_scale_hd", "Texture distance, detailed models", "For the detailed models seen up close.", 0x540, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    engine_field("tex_lod_scale_orphan_hd", "Texture distance, lone models", "For detailed models that have no simpler version for far away.", 0x544, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    engine_field("tex_lod_scale_lod", "Texture distance, distant models", "For the first simpler version, which replaces the detailed model far away.", 0x548, Kind::F32, &[c("0.5", 0.5), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("8", 8.0)], When::Now),
    engine_field("tex_lod_scale_slod1", "Texture distance, far models 1", "For the next simpler version, seen from farther away.", 0x54c, Kind::F32, &[c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("6", 6.0), c("8", 8.0), c("16", 16.0)], When::Now),
    engine_field("tex_lod_scale_slod2", "Texture distance, far models 2", "For the second version of far models.", 0x550, Kind::F32, &[c("2", 2.0), c("4", 4.0), c("6", 6.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("32", 32.0)], When::Now),
    engine_field("tex_lod_scale_slod3", "Texture distance, far models 3", "For the third version of far models.", 0x554, Kind::F32, &[c("4", 4.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("24", 24.0), c("32", 32.0), c("64", 64.0)], When::Now),
    engine_field("tex_lod_scale_slod4", "Texture distance, far models 4", "For the simplest version, seen from the farthest away.", 0x558, Kind::F32, &[c("8", 8.0), c("16", 16.0), c("24", 24.0), c("32", 32.0), c("48", 48.0), c("64", 64.0), c("128", 128.0)], When::Now),
    engine_field("small_cull_threshold", "Small cull threshold", "How small an object may look, in degrees, before the title no longer loads it.", 0x55c, Kind::F32, &[c("0", 0.0), c("0.5", 0.5), c("1", 1.0), c("2", 2.0), c("4", 4.0)], When::Now),
    engine_field("max_tex_upgrades_per_frame", "Texture upgrades a frame", "Texture detail upgrades the streamer makes a frame at most.", 0x560, Kind::I32, &[c("1", 1.0), c("2", 2.0), c("5", 5.0), c("10", 10.0), c("20", 20.0), c("40", 40.0)], When::Now),
    engine_field("texture_streaming_quality", "Texture streaming quality", "Quality of texture streaming.", 0x564, Kind::I32, QUALITY, When::Now),
    engine_field("lens_flares_screen_res_div_exponent", "Lens flare resolution shift", "Resolution of lens flares, as a power-of-two division of the screen.", 0x568, Kind::I32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0)], When::Now),
    engine_field("ped_prop_max_texture_quality", "People props texture limit", "Highest texture quality of people's props.", 0x580, Kind::I32, QUALITY, When::Now),
    // The title takes a new level only when it makes its renderer, at the start or at a frame reset.
    // Changing this field does not ask for a reset, so a live change has no effect.
    engine_field("rt_directional_shadows", "Ray-traced sun shadows", "Ray-traced shadows of the sun.", 0x588, Kind::I32, UP_TO_MEDIUM, When::Start("the title takes it up only when it makes its renderer")),
    Setting {
        key: "rt_directional_shadows_outlines",
        page: Page::Engine,
        label: "Detailed leaf and fence shadows",
        about: "Leaves and fences cast their real shape in ray-traced sun shadows. Has no effect while Ray-traced sun shadows is set to Low.",
        target: Target::SunShadowOutlines,
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    // The scene these are traced in (0x84CEA58) is made once, at the start, with 33 instance lists above Low and
    // one at Low. The title reads the field again at any frame reset (0x5B28110), and between Low and the rest it
    // does not hold: turned up, the passes read past the one list (0x4EAB820); turned down, the bit lists shrink to
    // Low's size (0x5B28160) under a scene that still has more (0x3283045), and the heap breaks.
    engine_field("rt_local_shadows", "Ray-traced local shadows", "Ray-traced shadows of local lights.", 0x58c, Kind::I32, UP_TO_MEDIUM, When::Start("the title makes the scene they are traced in once, at start")),
    engine_field("rt_lod_light_shadows", "Ray-traced distant lights", "Ray-traced shadows of distant lights.", 0x590, Kind::Bool, SWITCH, When::Now),
    engine_field("rt_dynamic_shadows", "Ray-traced moving shadows", "Ray-traced shadows of moving objects.", 0x591, Kind::Bool, SWITCH, When::Now),
    engine_field("shadow_alpha_shadow_quality", "See-through shadow quality", "Quality of shadows of see-through surfaces.", 0x59c, Kind::I32, WITHOUT_ULTRA, When::Start("The title reads it only while it sets up its renderer.")),
    engine_field("shadow_alpha_tinted_shadows", "Tinted see-through shadows", "Tinted shadows of see-through surfaces.", 0x5a0, Kind::Bool, SWITCH, When::Now),
    engine_field("shadow_grass_shadows", "Grass shadows", "Quality of grass shadows.", 0x5a4, Kind::I32, UP_TO_MEDIUM, When::Now),
    engine_field("shadow_particle_shadows", "Particle shadows", "Shadows of particles.", 0x5a9, Kind::Bool, SWITCH, When::Now),
    engine_field("shadow_soft_shadows", "Soft shadows", "Soft shadows.", 0x5ac, Kind::I32, QUALITY, When::Reset),
    engine_field("tree_quality", "Tree quality", "Quality of trees.", 0x5c8, Kind::I32, QUALITY, When::Now),
    engine_field("tree_tessellation_enabled", "Tree tessellation", "Tessellation of trees.", 0x5cc, Kind::Bool, SWITCH, When::Now),
    engine_field("imposter_quality", "Imposter quality", "Quality of imposters (flat stand-ins for distant objects).", 0x5d0, Kind::I32, WITHOUT_MEDIUM, When::Now),
    engine_field("vehicle_lod_bias", "Vehicle detail bias", "Detail bias of vehicles.", 0x5d4, Kind::F32, &[c("-1", -1.0), c("-0.5", -0.5), c("0", 0.0), c("0.5", 0.5), c("1", 1.0)], When::Now),
    engine_field("vehicle_hd_count", "High-detail vehicles", "Vehicles in high detail at once.", 0x5dc, Kind::I32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("6", 6.0), c("8", 8.0)], When::Now),
    engine_field("volumetrics_lighting_quality", "Volumetric lighting quality", "Quality of the lighting of volumetric effects.", 0x5e0, Kind::I32, QUALITY, When::Reset),
    engine_field("volumetrics_raymarch_resolution_unclamped", "Volumetrics raymarch resolution unclamped", "Draws fog, clouds and light shafts at half the render size in place of three eighths.", 0x5e8, Kind::Bool, SWITCH, When::Start("it sizes about 75 textures and buffers, made with the renderer")),
    engine_field("water_simulation_quality", "Water simulation quality", "Quality of the water simulation.", 0x604, Kind::I32, QUALITY, When::Reset),
    engine_field("water_surface_wave_sim_quality", "Water wave simulation", "Quality of the water surface wave simulation.", 0x608, Kind::I32, QUALITY, When::Now),
    engine_field("water_tessellation_quality", "Water tessellation", "Tessellation of water.", 0x60c, Kind::I32, QUALITY, When::Now),
    engine_field("world_height_shadow_quality", "Height-map shadow quality", "Quality of the world height-map shadows.", 0x614, Kind::F32, &[c("0", 0.0), c("1", 1.0)], When::Now),
    engine_field("timecycle_quality", "Time-of-day quality", "Quality of the time-of-day effects.", 0x61c, Kind::I32, QUALITY, When::Now),
    engine_field("manual_mip_bias", "Texture level bias", "Texture level bias added by hand (below 0 sharper, above 0 blurrier).", 0x620, Kind::F32, &[c("-2", -2.0), c("-1.5", -1.5), c("-1", -1.0), c("-0.5", -0.5), c("0", 0.0), c("0.5", 0.5), c("1", 1.0)], When::Start("the title reads it once, with its render targets")),
    Setting {
        key: "controller_light_bar",
        page: Page::Controller,
        label: "Light bar effect",
        about: "Police lights on the light bar. Turn this off to keep your Light bar color on all the time. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::LightBar),
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_light_bar_color",
        page: Page::Controller,
        label: "Light bar color",
        about: "Not on PS5. The light bar's color while the police are not chasing you. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::LightBarColor),
        choices: LIGHT_BAR_COLORS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_light_bar_first",
        page: Page::Controller,
        label: "First character light bar",
        about: "Not on PS5. Replaces Light bar color for the first character. Police lights still win. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::FirstLightBar),
        choices: LIGHT_BAR_COLORS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_light_bar_second",
        page: Page::Controller,
        label: "Second character light bar",
        about: "Not on PS5. Replaces Light bar color for the second character. Police lights still win. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::SecondLightBar),
        choices: LIGHT_BAR_COLORS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_wanted_stars",
        page: Page::Controller,
        label: "Wanted stars on player lights",
        about: "DualSense only, not on PS5. Player lights show wanted stars like PS5 player numbers. All off with none, all five blink at six.",
        target: Target::Controller(ControllerOption::WantedStars),
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_speaker",
        page: Page::Controller,
        label: "Controller speaker",
        about: "DualSense: phone, calls, GPS and police radio on its speaker, or on your normal output too. Off with headphones in the controller.",
        target: Target::Controller(ControllerOption::Speaker),
        choices: &[c("off", 0.0), c("on", 1.0), c("both", 2.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_speaker_volume",
        page: Page::Controller,
        label: "Controller speaker volume",
        about: "DualSense: how loud its speaker is, 1 to 10. Needs Controller speaker on.",
        target: Target::Controller(ControllerOption::SpeakerVolume),
        choices: &[
            c("1", 64.0), c("2", 68.0), c("3", 72.0), c("4", 76.0), c("5", 80.0), c("6", 84.0), c("7", 88.0),
            c("8", 92.0), c("9", 96.0), c("10", 100.0),
        ],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_mute_button",
        page: Page::Controller,
        label: "Mute button",
        about: "DualSense: a press moves its speaker's sounds to the normal output, or back. Lit while muted.",
        target: Target::Controller(ControllerOption::MuteButton),
        choices: &[c("off", 0.0), c("controller speaker", 1.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_speaker_phone",
        page: Page::Controller,
        label: "Controller phone and GPS",
        about: "DualSense: phone, calls and GPS play on the controller. Needs Controller speaker on.",
        target: Target::Controller(ControllerOption::PhoneSpeaker),
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_cop_scanner",
        page: Page::Controller,
        label: "Controller cop scanner",
        about: "DualSense: the cop scanner plays on the controller. Needs Controller speaker on.",
        target: Target::Controller(ControllerOption::CopScanner),
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_connection",
        page: Page::Controller,
        label: "Controller connection",
        about: "Auto: cable if it's in, else Bluetooth. Bluetooth: always wireless. USB: no haptics or sound without cable. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::Connection),
        choices: &[c("auto", 0.0), c("bluetooth", 1.0), c("usb", 2.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_vibration_strength",
        page: Page::Controller,
        label: "Vibration strength",
        about: "DualSense, on top of the game's own vibration setting: off there is off here. A low Windows volume for the controller makes it weaker.",
        target: Target::Controller(ControllerOption::VibrationStrength),
        choices: &[
            c("off", 0.0), c("1", 0.1), c("2", 0.2), c("3", 0.3), c("4", 0.4), c("5", 0.5), c("6", 0.6),
            c("7", 0.7), c("8", 0.8), c("9", 0.9), c("10", 1.0),
        ],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_haptics_boost",
        page: Page::Controller,
        label: "Haptics boost",
        about: "DualSense, USB and Bluetooth. Makes vibration stronger than on PS5, up to about Xbox strength at Max.",
        target: Target::Controller(ControllerOption::HapticsBoost),
        choices: HAPTICS_BOOSTS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_trigger_strength",
        page: Page::Controller,
        label: "Trigger strength",
        about: "DualSense: how strong the adaptive triggers are. 10 is as on PS5. Above 10: stronger than PS5, uses more battery.",
        target: Target::Controller(ControllerOption::TriggerStrength),
        choices: TRIGGER_LEVELS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_trigger_aim",
        page: Page::Controller,
        label: "Aim trigger",
        about: "Not on PS5. L2 on foot and as a passenger. Default and when unsure: Trigger strength. Above 10: stronger than PS5, uses more battery.",
        target: Target::Controller(ControllerOption::AimTrigger),
        choices: TRIGGER_LEVELS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_trigger_shoot",
        page: Page::Controller,
        label: "Shoot trigger",
        about: "Not on PS5. R2 on foot and as a passenger. Default and when unsure: Trigger strength. Above 10: stronger than PS5, uses more battery.",
        target: Target::Controller(ControllerOption::ShootTrigger),
        choices: TRIGGER_LEVELS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_trigger_brake",
        page: Page::Controller,
        label: "Brake trigger",
        about: "Not on PS5. L2 in the driver's seat of any vehicle. Default and when unsure: Trigger strength. Above 10: stronger than PS5, uses more battery.",
        target: Target::Controller(ControllerOption::BrakeTrigger),
        choices: TRIGGER_LEVELS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_trigger_gas",
        page: Page::Controller,
        label: "Gas trigger",
        about: "Not on PS5. R2 in the driver's seat of any vehicle. Default and when unsure: Trigger strength. Above 10: stronger than PS5, uses more battery.",
        target: Target::Controller(ControllerOption::GasTrigger),
        choices: TRIGGER_LEVELS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_trigger_stiffness",
        page: Page::Controller,
        label: "Always on stiffness",
        about: "Not on PS5, uses more battery. Steady resistance on both triggers, 10 is full. Adds to light game effects. Off in menus, the map and F10.",
        target: Target::Controller(ControllerOption::AlwaysOnStiffness),
        choices: STIFFNESS_LEVELS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_touchpad",
        page: Page::Controller,
        label: "Touchpad",
        about: "Not on PS5. One finger moves around the map, two zoom it. Swipes are D-pad presses outside the map. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::Touchpad),
        choices: &[c("off", 0.0), c("map", 1.0), c("swipes", 3.0), c("map and swipes", 2.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_touchpad_sensitivity",
        page: Page::Controller,
        label: "Touchpad sensitivity",
        about: "How fast the touchpad moves and zooms the map, 1 to 10. Higher also takes shorter swipes. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::TouchSpeed),
        choices: &[
            c("1", 0.3), c("2", 0.45), c("3", 0.6), c("4", 0.8), c("5", 1.0), c("6", 1.25), c("7", 1.5),
            c("8", 1.9), c("9", 2.4), c("10", 3.0),
        ],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_touchpad_invert",
        page: Page::Controller,
        label: "Invert touchpad map",
        about: "Off: you move across the map the way your finger goes. On: your finger pulls the map along. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::TouchInvert),
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_swipe_up",
        page: Page::Controller,
        label: "Swipe up",
        about: "What this swipe on the touchpad presses while you play. Needs Swipes on under Touchpad. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::SwipeUp),
        choices: PAD_BUTTONS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_swipe_down",
        page: Page::Controller,
        label: "Swipe down",
        about: "What this swipe on the touchpad presses while you play. Needs Swipes on under Touchpad. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::SwipeDown),
        choices: PAD_BUTTONS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_swipe_left",
        page: Page::Controller,
        label: "Swipe left",
        about: "What this swipe on the touchpad presses while you play. Needs Swipes on under Touchpad. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::SwipeLeft),
        choices: PAD_BUTTONS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_swipe_right",
        page: Page::Controller,
        label: "Swipe right",
        about: "What this swipe on the touchpad presses while you play. Needs Swipes on under Touchpad. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::SwipeRight),
        choices: PAD_BUTTONS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_swipe_up_hold",
        page: Page::Controller,
        label: "Swipe up and hold",
        about: "Held down while the finger stays after the swipe. Off: only the swipe. Needs Swipes on. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::SwipeHoldUp),
        choices: PAD_BUTTONS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_swipe_down_hold",
        page: Page::Controller,
        label: "Swipe down and hold",
        about: "Held down while the finger stays after the swipe. Off: only the swipe. Needs Swipes on. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::SwipeHoldDown),
        choices: PAD_BUTTONS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_swipe_left_hold",
        page: Page::Controller,
        label: "Swipe left and hold",
        about: "Held down while the finger stays after the swipe. Off: only the swipe. Needs Swipes on. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::SwipeHoldLeft),
        choices: PAD_BUTTONS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_swipe_right_hold",
        page: Page::Controller,
        label: "Swipe right and hold",
        about: "Held down while the finger stays after the swipe. Off: only the swipe. Needs Swipes on. Also works with a PS4 controller.",
        target: Target::Controller(ControllerOption::SwipeHoldRight),
        choices: PAD_BUTTONS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_cross",
        page: Page::Controller,
        label: "Cross / A",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapCross),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_circle",
        page: Page::Controller,
        label: "Circle / B",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapCircle),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_square",
        page: Page::Controller,
        label: "Square / X",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapSquare),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_triangle",
        page: Page::Controller,
        label: "Triangle / Y",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapTriangle),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_l1",
        page: Page::Controller,
        label: "L1 / LB",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapL1),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_r1",
        page: Page::Controller,
        label: "R1 / RB",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapR1),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_l2",
        page: Page::Controller,
        label: "L2 / LT",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapL2),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_r2",
        page: Page::Controller,
        label: "R2 / RT",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapR2),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_l3",
        page: Page::Controller,
        label: "L3 / LS",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapL3),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_r3",
        page: Page::Controller,
        label: "R3 / RS",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapR3),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_up",
        page: Page::Controller,
        label: "D-pad up",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapUp),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_down",
        page: Page::Controller,
        label: "D-pad down",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDown),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_left",
        page: Page::Controller,
        label: "D-pad left",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapLeft),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_right",
        page: Page::Controller,
        label: "D-pad right",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapRight),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_options",
        page: Page::Controller,
        label: "Options / Menu",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapOptions),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_touchpad_click",
        page: Page::Controller,
        label: "Create / Touchpad click / View",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapTouchpad),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_cross",
        page: Page::Controller,
        label: "Cross / A",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveCross),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_circle",
        page: Page::Controller,
        label: "Circle / B",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveCircle),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_square",
        page: Page::Controller,
        label: "Square / X",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveSquare),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_triangle",
        page: Page::Controller,
        label: "Triangle / Y",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveTriangle),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_l1",
        page: Page::Controller,
        label: "L1 / LB",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveL1),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_r1",
        page: Page::Controller,
        label: "R1 / RB",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveR1),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_l2",
        page: Page::Controller,
        label: "L2 / LT",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveL2),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_r2",
        page: Page::Controller,
        label: "R2 / RT",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveR2),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_l3",
        page: Page::Controller,
        label: "L3 / LS",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveL3),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_r3",
        page: Page::Controller,
        label: "R3 / RS",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveR3),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_up",
        page: Page::Controller,
        label: "D-pad up",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveUp),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_down",
        page: Page::Controller,
        label: "D-pad down",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveDown),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_left",
        page: Page::Controller,
        label: "D-pad left",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveLeft),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_right",
        page: Page::Controller,
        label: "D-pad right",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveRight),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_options",
        page: Page::Controller,
        label: "Options / Menu",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveOptions),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drive_touchpad_click",
        page: Page::Controller,
        label: "Create / Touchpad click / View",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDriveTouchpad),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_cross",
        page: Page::Controller,
        label: "Cross / A",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatCross),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_circle",
        page: Page::Controller,
        label: "Circle / B",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatCircle),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_square",
        page: Page::Controller,
        label: "Square / X",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatSquare),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_triangle",
        page: Page::Controller,
        label: "Triangle / Y",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatTriangle),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_l1",
        page: Page::Controller,
        label: "L1 / LB",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatL1),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_r1",
        page: Page::Controller,
        label: "R1 / RB",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatR1),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_l2",
        page: Page::Controller,
        label: "L2 / LT",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatL2),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_r2",
        page: Page::Controller,
        label: "R2 / RT",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatR2),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_l3",
        page: Page::Controller,
        label: "L3 / LS",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatL3),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_r3",
        page: Page::Controller,
        label: "R3 / RS",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatR3),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_up",
        page: Page::Controller,
        label: "D-pad up",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatUp),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_down",
        page: Page::Controller,
        label: "D-pad down",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatDown),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_left",
        page: Page::Controller,
        label: "D-pad left",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatLeft),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_right",
        page: Page::Controller,
        label: "D-pad right",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatRight),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_options",
        page: Page::Controller,
        label: "Options / Menu",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatOptions),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_boat_touchpad_click",
        page: Page::Controller,
        label: "Create / Touchpad click / View",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapBoatTouchpad),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_cross",
        page: Page::Controller,
        label: "Cross / A",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyCross),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_circle",
        page: Page::Controller,
        label: "Circle / B",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyCircle),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_square",
        page: Page::Controller,
        label: "Square / X",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlySquare),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_triangle",
        page: Page::Controller,
        label: "Triangle / Y",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyTriangle),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_l1",
        page: Page::Controller,
        label: "L1 / LB",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyL1),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_r1",
        page: Page::Controller,
        label: "R1 / RB",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyR1),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_l2",
        page: Page::Controller,
        label: "L2 / LT",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyL2),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_r2",
        page: Page::Controller,
        label: "R2 / RT",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyR2),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_l3",
        page: Page::Controller,
        label: "L3 / LS",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyL3),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_r3",
        page: Page::Controller,
        label: "R3 / RS",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyR3),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_up",
        page: Page::Controller,
        label: "D-pad up",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyUp),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_down",
        page: Page::Controller,
        label: "D-pad down",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyDown),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_left",
        page: Page::Controller,
        label: "D-pad left",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyLeft),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_right",
        page: Page::Controller,
        label: "D-pad right",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyRight),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_options",
        page: Page::Controller,
        label: "Options / Menu",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyOptions),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_fly_touchpad_click",
        page: Page::Controller,
        label: "Create / Touchpad click / View",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapFlyTouchpad),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_cross",
        page: Page::Controller,
        label: "Cross / A",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneCross),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_circle",
        page: Page::Controller,
        label: "Circle / B",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneCircle),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_square",
        page: Page::Controller,
        label: "Square / X",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneSquare),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_triangle",
        page: Page::Controller,
        label: "Triangle / Y",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneTriangle),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_l1",
        page: Page::Controller,
        label: "L1 / LB",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneL1),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_r1",
        page: Page::Controller,
        label: "R1 / RB",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneR1),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_l2",
        page: Page::Controller,
        label: "L2 / LT",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneL2),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_r2",
        page: Page::Controller,
        label: "R2 / RT",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneR2),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_l3",
        page: Page::Controller,
        label: "L3 / LS",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneL3),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_r3",
        page: Page::Controller,
        label: "R3 / RS",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneR3),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_up",
        page: Page::Controller,
        label: "D-pad up",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneUp),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_down",
        page: Page::Controller,
        label: "D-pad down",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneDown),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_left",
        page: Page::Controller,
        label: "D-pad left",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneLeft),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_right",
        page: Page::Controller,
        label: "D-pad right",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneRight),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_options",
        page: Page::Controller,
        label: "Options / Menu",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneOptions),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_remap_drone_touchpad_click",
        page: Page::Controller,
        label: "Create / Touchpad click / View",
        about: "What this button presses while you play. Menus, the map and F10 stay normal. Prompts on screen still show the original buttons.",
        target: Target::Controller(ControllerOption::RemapDroneTouchpad),
        choices: ANY_BUTTON,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_edge_left_paddle",
        page: Page::Controller,
        label: "Left paddle",
        about: "DualSense Edge only, untested: the button its left paddle also presses.",
        target: Target::Controller(ControllerOption::LeftPaddle),
        choices: PAD_BUTTONS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_edge_right_paddle",
        page: Page::Controller,
        label: "Right paddle",
        about: "DualSense Edge only, untested: the button its right paddle also presses.",
        target: Target::Controller(ControllerOption::RightPaddle),
        choices: PAD_BUTTONS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_edge_left_fn",
        page: Page::Controller,
        label: "Left Fn",
        about: "DualSense Edge only, untested: the button its left Fn button also presses.",
        target: Target::Controller(ControllerOption::LeftFn),
        choices: PAD_BUTTONS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "controller_edge_right_fn",
        page: Page::Controller,
        label: "Right Fn",
        about: "DualSense Edge only, untested: the button its right Fn button also presses.",
        target: Target::Controller(ControllerOption::RightFn),
        choices: PAD_BUTTONS,
        when: When::Now,
        env: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str, width: usize) -> usize {
        let mut lines = 1;
        let mut col = 0;
        for word in text.split_whitespace() {
            let w = word.chars().count();
            if col > 0 && col + 1 + w <= width {
                col += 1 + w;
            } else {
                if col > 0 {
                    lines += 1;
                }
                col = w;
            }
        }
        lines
    }

    #[test]
    fn frame_rate_offers_120_as_a_u32_cap_with_matching_text() {
        let def = SETTINGS.iter().find(|s| s.key == "frame_rate").unwrap();
        assert_eq!(def.target, Target::Field { at: 0x660, kind: Kind::U32 });
        assert_eq!(def.env, Some("LARP_FRAME_RATE"));
        let caps: Vec<_> = def.choices.iter().map(|c| (c.text, c.value)).collect();
        assert_eq!(caps, [("20", 20.0), ("30", 30.0), ("40", 40.0), ("60", 60.0), ("120", 120.0)]);
        for c in def.choices {
            assert_eq!(c.text.parse::<f64>().unwrap(), c.value);
            assert_eq!(c.value.fract(), 0.0);
        }
    }

    #[test]
    fn aspect_groups_include_common_display_variants() {
        for (w, h, label) in [
            (1366, 768, "16:9"),
            (2880, 1800, "16:10"),
            (2560, 1080, "21:9"),
            (3440, 1440, "21:9"),
            (3840, 1600, "21:9"),
            (5120, 2160, "21:9"),
            (5120, 1440, "32:9"),
            (2160, 1440, "3:2"),
            (1440, 1080, "4:3"),
        ] {
            assert_eq!(aspect_group(w, h).map(Aspect::as_str), Some(label));
        }
        for (w, h) in [(0, 0), (100, 0), (1920, 1920), (1920, 1080 * 2)] {
            assert_eq!(aspect_group(w, h), None);
        }
    }

    #[test]
    fn resolution_offers_listed_and_patched_sizes_in_descending_order() {
        let def = SETTINGS.iter().find(|s| s.key == "resolution").unwrap();
        let sizes: Vec<(u32, u32)> = def.choices.iter().map(|c| size_of(c.value)).collect();
        assert_eq!(sizes.len(), 24);
        assert!(sizes.windows(2).all(|pair| pair[0] > pair[1]));
        for (w, h) in TITLE_SIZES {
            assert!(sizes.contains(&(w, h)), "{w}x{h}");
            assert!(title_lists(w, h));
        }
        for c in def.choices {
            let (w, h) = size_of(c.value);
            assert_eq!(c.text, format!("{w}x{h}"));
            assert_eq!(output_choice(&c.text.to_uppercase()), Some((w, h)));
            // Only offer unlisted sizes covered by the hosted patches.
            if !title_lists(w, h) {
                assert!(aspect_group(w, h).is_some(), "{w}x{h}");
                assert!((640..=7680).contains(&w) && (360..=4320).contains(&h));
            }
        }
        assert_eq!(ui_plane(2560, 1600), (3840, 2400));
        assert_eq!(ui_plane(1920, 1200), (3840, 2400));
        assert_eq!(ui_plane(3840, 2400), (3878, 2424));
        assert_eq!(ui_plane(5120, 2160), (5171, 2182));
        assert_eq!(ui_plane(1920, 1080), (3840, 2160));
        assert_eq!(output_choice(" 2560x1600 "), Some((2560, 1600)));
        assert!(!title_lists(2560, 1600));
        assert_eq!(output_choice("3441x1440"), None);
    }

    #[test]
    fn ultrawide_preset_requests_the_any_resolution_patches_at_launch() {
        let def = SETTINGS.iter().find(|s| s.key == "resolution").unwrap();
        assert!(def.at_launch());
        assert_eq!(def.env, Some("LARP_RESOLUTION"));
        let (w, h) = output_choice(" 3440X1440 ").unwrap();
        assert_eq!((w, h), (3440, 1440));
        assert!(!title_lists(w, h));
        assert_eq!(ui_plane(w, h), (5160, 2160));
    }

    #[test]
    fn native_mode_and_series_s_help_fit_the_menu() {
        let mode = SETTINGS.iter().find(|s| s.key == "upscaler_mode").unwrap();
        assert!(lines(mode.about, 74) <= 2);
        assert_eq!(mode.target.layer_default(), None);
        assert!(mode.about.contains("Ultra Quality is the default"));
        assert!(mode.is_default_value("Auto") && mode.is_default_value("default"));
        assert!(!mode.is_default_value("performance"));
        assert!(!SETTINGS.iter().find(|s| s.key == "perf_alerts").unwrap().is_default_value("problems"));
        for size in ["1920x1080", "2560x1440"] {
            assert!(mode.about.contains(size));
            assert!(output_choice(size).is_some());
        }
        assert!(mode.choices.iter().any(|c| c.text == "native" && c.value == 1.0));
        assert!(mode.choices.iter().any(|c| c.text == "quality" && c.value == 2.0 / 3.0));
        assert!(mode.choices.iter().any(|c| c.text == "performance" && c.value == 0.5));
    }

    #[test]
    fn neural_rendering_is_opt_in_and_defaults_to_full_resolution() {
        assert_eq!(Target::NeuralRendering.layer_default(), Some("off"));
        let def = SETTINGS.iter().find(|s| s.key == "neural_rendering_scale").unwrap();
        assert_eq!(def.target, Target::NeuralRenderingScale);
        assert_eq!(def.target.layer_default(), Some("100%"));
        assert_eq!(def.choices, &[c("100%", 1.0), c("75%", 0.75), c("50%", 0.5), c("25%", 0.25)]);
    }

    #[test]
    fn neural_rendering_controls_are_live_picture_settings_with_no_environment_lock() {
        for (key, default) in [
            ("neural_rendering_passes", "1x"),
            ("neural_rendering_style", "natural"),
            ("neural_rendering_strength", "100%"),
            ("neural_rendering_detail", "100%"),
            ("neural_rendering_local_tone", "0%"),
            ("neural_rendering_skin_detail", "auto"),
            ("neural_rendering_auto_mask", "on"),
            ("neural_rendering_preset", "auto"),
        ] {
            let def = SETTINGS.iter().find(|s| s.key == key).unwrap();
            assert_eq!((def.page, def.when, def.env), (Page::Picture, When::Now, None), "{key}");
            assert_eq!(def.target.layer_default(), Some(default), "{key}");
            assert!(def.choices.iter().any(|c| c.text == default), "{key}");
            assert!(!def.target.in_block() && !def.at_launch(), "{key}");
        }
    }

    #[test]
    fn rain_fix_is_a_live_override_with_an_editable_default() {
        let def = SETTINGS.iter().find(|s| s.key == "rain_fix").unwrap();
        assert_eq!(def.page, Page::Picture);
        assert_eq!(def.target, Target::RainFix);
        assert_eq!(def.when, When::Now);
        assert_eq!(def.choices, SWITCH);
        assert_eq!(def.env, None, "the launcher must not lock the F10 switch");
        assert_eq!(def.target.layer_default(), Some("launcher"));
        assert!(!def.target.in_block() && !def.at_launch());
        assert!(def.label.len() < 32 && lines(def.about, 74) <= 2);
    }

    #[test]
    fn frame_pacing_is_a_live_switch_that_defaults_to_on() {
        let def = SETTINGS.iter().find(|s| s.key == "frame_pacing").unwrap();
        assert_eq!((def.page, def.target, def.when), (Page::Picture, Target::FramePacing, When::Now));
        assert_eq!(def.choices, SWITCH);
        assert_eq!(def.env, Some("LARP_FRAME_PACING"));
        assert_eq!(def.target.layer_default(), Some("on"));
        assert!(!def.target.in_block() && !def.at_launch());
        assert!(def.label.len() < 32 && lines(def.about, 74) <= 2);
    }

    #[test]
    fn each_stick_has_a_live_sensitivity_and_curve_that_default_to_no_change() {
        for (key, target, choices, default) in [
            ("left_stick_sensitivity", Target::StickSensitivity(Stick::Left), STICK_SCALES, "100%"),
            ("left_stick_curve", Target::StickCurve(Stick::Left), STICK_CURVES, "linear"),
            ("right_stick_sensitivity", Target::StickSensitivity(Stick::Right), STICK_SCALES, "100%"),
            ("right_stick_curve", Target::StickCurve(Stick::Right), STICK_CURVES, "linear"),
        ] {
            let def = SETTINGS.iter().find(|s| s.key == key).unwrap();
            assert_eq!((def.page, def.target, def.when), (Page::Picture, target, When::Now), "{key}");
            assert_eq!(def.choices, choices, "{key}");
            assert_eq!(def.target.layer_default(), Some(default), "{key}");
            assert!(def.choices.iter().any(|c| c.text == default), "{key}");
            assert!(!def.target.in_block() && !def.at_launch(), "{key}");
            assert!(def.label.len() < 32 && lines(def.about, 74) <= 2, "{key}");
        }
    }

    #[test]
    fn texture_cuts_are_live_and_custom_starts_as_protect_near() {
        for (key, count, default) in [
            ("nearest", 2, "never cut"), ("near", 2, "never cut"), ("middle", 4, "cut once"), ("farther", 3, "cut later"),
            ("far", 2, "standard"),
        ] {
            let def = SETTINGS.iter().find(|s| s.key == format!("texture_cut_{key}")).unwrap();
            assert_eq!((def.when, def.page), (When::Now, Page::Picture), "{key}");
            assert_eq!(def.target.layer_default(), Some(default));
            assert!(def.choice_index(default).is_some());
            assert_eq!((def.choices.len(), def.choices[0].text, def.choices[0].value), (count, "standard", 0.0));
            assert!(!def.target.in_block() && !def.at_launch());
        }
        let def = SETTINGS.iter().find(|s| s.key == "texture_cut").unwrap();
        assert_eq!((def.when, def.target.layer_default()), (When::Now, Some("protect near")));
        assert_eq!(def.choices.iter().map(|c| c.text).collect::<Vec<_>>(), ["protect near", "cut all", "custom"]);
    }

    #[test]
    fn yellow_tint_is_a_live_opt_in_picture_setting() {
        let def = SETTINGS.iter().find(|s| s.key == "yellow_tint").unwrap();
        assert_eq!(def.page, Page::Picture);
        assert_eq!(def.target, Target::YellowTint);
        assert_eq!(def.when, When::Now);
        assert_eq!(def.target.layer_default(), Some("100%"));
        assert_eq!(def.choices, PERCENT);
        assert_eq!(def.choices.len(), 101);
        for (percent, choice) in def.choices.iter().enumerate() {
            assert_eq!((choice.text, choice.value), (format!("{percent}%").as_str(), percent as f64));
            assert_eq!(def.choice_index(choice.text), Some(percent));
            assert_eq!(def.choice_index(&percent.to_string()), Some(percent));
        }
        for outside in ["-1%", "101%", "101", "bad"] {
            assert_eq!(def.choice_index(outside), None, "{outside}");
        }
        assert_eq!(def.env, Some("LARP_YELLOW_TINT"));
        assert!(!def.target.in_block() && !def.at_launch());
        assert!(def.label.len() < 32 && lines(def.about, 74) <= 2);
    }

    #[test]
    fn panel_scale_is_a_live_picture_setting() {
        let def = SETTINGS.iter().find(|s| s.key == "panel_scale").unwrap();
        assert_eq!(def.page, Page::Picture);
        assert_eq!(def.target, Target::PanelScale);
        assert_eq!(def.target.layer_default(), Some("100%"));
        assert!(!def.target.in_block() && !def.at_launch());
        assert_eq!(def.when, When::Now);
        assert_eq!(def.env, Some("LARP_PANEL_SCALE"));
        assert!(def.label.len() < 32 && lines(def.about, 74) <= 2);
        assert_eq!(def.choices.len(), 11);
        for (choice, percent) in def.choices.iter().zip((75..=125).step_by(5)) {
            assert_eq!(choice.text, format!("{percent}%"));
            assert!((choice.value - f64::from(percent) / 100.0).abs() < 1e-9);
        }
    }

    #[test]
    fn perf_alerts_is_a_live_settings_only_option_that_starts_with_problems_only() {
        let def = SETTINGS.iter().find(|s| s.key == "perf_alerts").unwrap();
        assert_eq!(def.page, Page::Picture);
        assert_eq!(def.target, Target::PerfAlerts);
        assert_eq!(def.start_choice(), Some("problems"));
        assert_eq!(def.when, When::Now);
        assert_eq!(def.env, None, "settings.ini only: no launch variable, no cache key");
        assert!(!def.target.in_block() && !def.at_launch());
        assert!(def.label.len() < 32 && lines(def.about, 74) <= 2, "{}", def.about);
        let texts: Vec<&str> = def.choices.iter().map(|c| c.text).collect();
        assert_eq!(texts, ["problems", "always", "off"]);
        let values: Vec<f64> = def.choices.iter().map(|c| c.value).collect();
        assert_eq!(values, [1.0, 2.0, 0.0]);
        // The copy the in-game alerts point at.
        assert_eq!(def.label, "Perf Alerts");
        assert!(def.about.contains("F11") && !def.about.contains('\u{2014}'));
        // Next to the performance overlay's own option.
        let at = |key| SETTINGS.iter().position(|s| s.key == key).unwrap();
        assert_eq!(at("panel_key"), at("panel_scale") + 1);
        assert_eq!(at("perf_alerts"), at("panel_key") + 1);
    }

    #[test]
    fn hdr_picture_settings_are_live_and_fit_the_menu() {
        for (key, offset, first, last) in [
            ("hdr_peak_brightness", Some(0x484), 400.0, 4000.0),
            ("hdr_black_level", Some(0x488), 0.0, 100.0),
            ("hdr_brightness", Some(0x474), 0.0, 100.0),
            ("hdr_paper_white", None, 80.0, 500.0),
        ] {
            let def = SETTINGS.iter().find(|s| s.key == key).expect(key);
            assert_eq!(def.page, Page::Picture, "{key}");
            assert_eq!(def.when, When::Now, "{key}");
            match offset {
                Some(at) => assert_eq!(def.target, field(at, Kind::U32), "{key}"),
                None => {
                    assert_eq!(def.target, Target::HdrPaperWhite);
                    assert!(!def.target.in_block());
                    assert_eq!(def.env, Some("LARP_HDR_PAPER_WHITE"));
                }
            }
            assert_eq!(def.choices.first().map(|c| c.value), Some(first), "{key}");
            assert_eq!(def.choices.last().map(|c| c.value), Some(last), "{key}");
            assert!(def.choices.windows(2).all(|w| w[0].value < w[1].value), "{key}");
            assert!(def.label.len() < 32 && lines(def.about, 74) <= 2, "{key}: {}", def.about);
        }
        let hdr = SETTINGS.iter().position(|s| s.key == "hdr").unwrap();
        let keys: Vec<_> = SETTINGS[hdr + 1..hdr + 5].iter().map(|s| s.key).collect();
        assert_eq!(keys, ["hdr_peak_brightness", "hdr_black_level", "hdr_brightness", "hdr_paper_white"]);
    }

    #[test]
    fn frame_warp_is_a_live_f10_option_with_its_reach() {
        let warp = SETTINGS.iter().find(|s| s.key == "frame_warp").unwrap();
        assert_eq!(warp.page, Page::Picture);
        assert_eq!(warp.target.layer_default(), Some("off"));
        assert_eq!(warp.when, When::Now);
        assert!(!warp.target.in_block() && !warp.at_launch());
        // F10 draws the value at column 34 and two 74-column rows of help.
        assert!(warp.label.len() < 32 && lines(warp.about, 74) <= 2, "{}", warp.about);
        assert!(warp.about.starts_with("Experimental"));
        for needed in ["RTX", "nvngx_latewarp.dll", "upscaler", "DLSS FG", "not FSR/XeSS", "Off by default"] {
            assert!(warp.about.contains(needed), "{needed}");
        }
        let reach = SETTINGS.iter().find(|s| s.key == "frame_warp_reach").unwrap();
        assert_eq!(reach.page, Page::Picture);
        assert_eq!(reach.target, Target::FrameWarpReach);
        assert_eq!(reach.target.layer_default(), Some("1.9"));
        assert_eq!(reach.when, When::Now);
        assert_eq!(reach.env, Some("LARP_FRAME_WARP_MAX_DEG"));
        assert!(!reach.target.in_block() && !reach.at_launch());
        assert!(reach.label.len() < 32 && lines(reach.about, 74) <= 2, "{}", reach.about);
        let values: Vec<f64> = reach.choices.iter().map(|c| c.value).collect();
        assert_eq!(values, [1.0, 1.5, 1.9, 2.5, 3.0, 4.0]);
        for choice in reach.choices {
            assert_eq!(choice.text.parse::<f64>().unwrap(), choice.value);
        }
    }

    #[test]
    fn a_setting_without_a_start_choice_depends_on_something_else() {
        let without: Vec<_> = SETTINGS.iter()
            .filter(|s| s.page != Page::Engine && s.start_choice().is_none() && !s.key.starts_with("controller_remap_"))
            .map(|s| s.key)
            .collect();
        assert_eq!(without, [
            "resolution", "upscaler", "upscaler_mode", "frame_generator", "first_person_fov", "rain_fix",
            "controller_light_bar_color", "controller_light_bar_first", "controller_light_bar_second",
            "controller_connection", "controller_vibration_strength", "controller_trigger_strength",
            "controller_trigger_aim", "controller_trigger_shoot", "controller_trigger_brake", "controller_trigger_gas",
        ]);
        let start = |key| SETTINGS.iter().find(|s| s.key == key).unwrap().start_choice();
        assert_eq!((start("frame_rate"), start("reflex"), start("menu_key")), (Some("30"), Some("on"), Some("f10")));
    }

    #[test]
    fn every_key_is_in_the_table_once() {
        for (n, s) in SETTINGS.iter().enumerate() {
            assert!(SETTINGS[n + 1..].iter().all(|o| o.key != s.key), "{}", s.key);
            if let Some(env) = s.env {
                assert!(SETTINGS[n + 1..].iter().all(|o| o.env != Some(env)), "{env}");
            }
        }
    }

    #[test]
    fn faster_startup_is_off_and_the_map_keeps_its_zoom_until_changed_for_the_next_start() {
        for (key, target, choices, default) in [
            ("faster_startup", Target::FasterStartup, SWITCH, "off"),
            ("map_zoom_out", Target::MapZoomOut, MAP_ZOOMS, "1x"),
            ("map_zoom_in", Target::MapZoomIn, MAP_ZOOMS, "1x"),
        ] {
            let s = SETTINGS.iter().find(|s| s.key == key).unwrap();
            assert_eq!((s.target, s.choices, s.target.layer_default()), (target, choices, Some(default)), "{key}");
            assert!(s.choice_index(default).is_some(), "{key}");
            assert!(!s.target.in_block() && matches!(s.when, When::Start(_)), "{key}");
        }
    }

    #[test]
    fn small_geometry_blocks_are_off_unless_switched_on_and_change_at_the_next_start() {
        let s = SETTINGS.iter().find(|s| s.key == "small_geometry_blocks").unwrap();
        assert_eq!((s.target, s.choices), (Target::SmallGeometryBlocks, SWITCH));
        assert_eq!(s.target.layer_default(), Some("off"));
        assert!(!s.target.in_block() && matches!(s.when, When::Start(_)));
    }

    #[test]
    fn the_screen_effects_keep_the_titles_look_unless_asked() {
        let def = |key: &str| SETTINGS.iter().find(|s| s.key == key).unwrap();
        let blur = def("depth_of_field");
        assert_eq!((blur.target, blur.choices, blur.target.layer_default()), (Target::DepthOfField, SWITCH, Some("on")));
        assert!(matches!(blur.when, When::Start(_)));
        for key in
            ["bloom", "lens_flares", "vignette", "aim_vignette", "dark_edges", "heat_haze", "film_grain", "lens_distortion"]
        {
            let s = def(key);
            assert!(matches!(s.target, Target::EffectStrength(_)), "{key}");
            assert_eq!((s.page, s.choices, s.when), (Page::Picture, PERCENT, When::Now), "{key}");
            assert_eq!(s.target.layer_default(), Some("100%"), "{key}");
            assert!(!s.target.in_block() && !s.at_launch(), "{key}");
            assert_eq!(s.env, Some(format!("LARP_{}", key.to_ascii_uppercase()).as_str()), "{key}");
        }
    }

    #[test]
    fn effects_that_were_switches_still_read_on_and_off() {
        let s = SETTINGS.iter().find(|s| s.key == "vignette").unwrap();
        for (text, percent) in [("on", 100.0), ("OFF", 0.0), ("1", 100.0), ("0", 0.0), ("1%", 1.0), ("37", 37.0), ("62%", 62.0)] {
            assert_eq!(s.choice_index(text).map(|i| s.choices[i].value), Some(percent), "{text}");
        }
        assert_eq!(s.choice_index("101%"), None);
    }

    #[test]
    fn controller_options_are_live_on_their_own_page() {
        let defs: Vec<_> = SETTINGS.iter().filter(|s| matches!(s.target, Target::Controller(_))).collect();
        // One row for each option: the DualSense's, 16 buttons on foot and in
        // each of four seats, and the four back buttons of a DualSense Edge.
        assert_eq!(defs.len(), ControllerOption::COUNT);
        // Each character's colour is chosen from Light Bar Color's.
        for key in ["controller_light_bar_first", "controller_light_bar_second"] {
            let def = defs.iter().find(|s| s.key == key).unwrap();
            assert_eq!(def.choices, LIGHT_BAR_COLORS, "{key}");
            assert_eq!(def.target.layer_default(), Some("light bar color"), "{key}");
        }
        for def in SETTINGS.iter().filter(|s| s.page == Page::Controller) {
            assert!(matches!(def.target, Target::Controller(_)));
        }
        let haptics = defs.iter().find(|s| s.target == Target::Controller(ControllerOption::VibrationStrength)).unwrap();
        // Off, then 1 to 10, each stronger: 10, the default, the samples as
        // they are, as on a PS5, and 1 a tenth of that.
        assert_eq!(haptics.choices.len(), 11);
        assert_eq!((haptics.choices[0].text, haptics.choices[0].value), ("off", 0.0));
        assert_eq!((haptics.choices[1].text, haptics.choices[1].value), ("1", 0.1));
        assert_eq!((haptics.choices[10].text, haptics.choices[10].value), ("10", 1.0));
        assert_eq!(haptics.target.layer_default(), Some("10"));
        // The boost times that: off, as on a PS5, by default, and evenly up
        // to ten times at max.
        let boost = defs.iter().find(|s| s.target == Target::Controller(ControllerOption::HapticsBoost)).unwrap();
        let texts: Vec<_> = boost.choices.iter().map(|c| c.text).collect();
        assert_eq!(texts, ["off", "low", "medium", "high", "max"]);
        for (i, choice) in boost.choices.iter().enumerate() {
            assert_eq!(choice.value, 1.0 + 2.25 * i as f64);
        }
        assert_eq!(boost.target.layer_default(), Some("off"));
        for (level, pair) in (1..).zip(haptics.choices.windows(2)) {
            assert_eq!(pair[1].text, level.to_string());
            assert!(pair[1].value > pair[0].value);
        }
        // Every button is itself unless chosen, and can be every other: on
        // foot, driving, in a boat, flying and with a drone.
        let remaps: Vec<_> = defs.iter().filter(|s| s.choices == ANY_BUTTON).collect();
        assert_eq!(remaps.len(), 16 * 5);
        for (def, own) in remaps.iter().zip(ANY_BUTTON.iter().cycle()) {
            assert_eq!(def.target.layer_default(), Some(own.text));
            // That slot is the Xbox View button's: Create does it as well.
            let label = def.label.strip_prefix("Create / ").unwrap_or(def.label);
            assert!(label.eq_ignore_ascii_case(own.text), "{}", def.label);
            assert!(def.key.starts_with("controller_remap_"), "{}", def.key);
        }
        // The Edge's back buttons press nothing more unless chosen.
        let edge: Vec<_> = defs.iter().filter(|s| s.key.starts_with("controller_edge_")).collect();
        assert_eq!(edge.len(), 4);
        for def in edge {
            assert_eq!(def.choices, PAD_BUTTONS, "{}", def.key);
            assert_eq!(def.target.layer_default(), Some("off"));
            assert!(def.about.contains("Edge"), "{}", def.key);
        }
        for def in defs {
            assert!(def.key.starts_with("controller_"), "{}", def.key);
            assert_eq!((def.page, def.when, def.env), (Page::Controller, When::Now, None));
            assert!(def.target.layer_default().is_some() && !def.target.in_block() && !def.at_launch());
            assert!(def.label.len() < 32 && lines(def.about, 74) <= 2, "{}", def.about);
        }
    }

    #[test]
    fn every_engine_tweak_has_an_offered_level_on_each_console() {
        let engine: Vec<_> = SETTINGS.iter().filter(|s| s.page == Page::Engine).collect();
        assert_eq!(engine.len(), CONSOLE_LEVELS.len());
        for def in engine {
            for level in console_levels(def.key).unwrap_or_else(|| panic!("{}", def.key)) {
                assert!(def.choices.iter().any(|c| c.text == level), "{} {level}", def.key);
            }
            assert!(!def.is_default_value("default") && def.choice_index("default").is_none(), "{}", def.key);
        }
    }

    #[test]
    fn levels_left_out_keep_working_under_their_old_names() {
        let def = |key: &str| SETTINGS.iter().find(|s| s.key == key).unwrap();
        let value = |key: &str, text: &str| def(key).choice_index(text).map(|i| def(key).choices[i].value);
        for (key, level, same) in SAME_LEVEL {
            let def = def(key);
            assert!(def.choices.iter().all(|c| c.value != *level), "{key} {level}");
            assert!(def.choices.iter().any(|c| c.value == *same), "{key} {same}");
            assert_eq!(value(key, &level.to_string()), Some(*same), "{key} {level}");
        }
        for (key, texts) in [
            ("reflection_quality", [("low", 0.0), ("medium", 1.0), ("high", 1.0), ("ultra", 1.0)]),
            ("rt_directional_shadows", [("low", 0.0), ("medium", 1.0), ("high", 1.0), ("Ultra", 1.0)]),
            ("shadow_alpha_shadow_quality", [("low", 0.0), ("medium", 1.0), ("high", 2.0), ("ultra", 1.0)]),
            ("decal_quality", [("low", 0.0), ("medium", 0.0), ("high", 2.0), ("ultra", 2.0)]),
            ("imposter_quality", [("low", 0.0), ("medium", 0.0), ("high", 2.0), ("ultra", 3.0)]),
            // Not confirmed as alike, so all four stay.
            ("shadow_soft_shadows", [("low", 0.0), ("medium", 1.0), ("high", 2.0), ("ultra", 3.0)]),
            ("lighting_quality", [("low", 0.0), ("medium", 1.0), ("high", 1.0), ("ultra", 1.0)]),
            ("directional_shadow_quality", [("low", 0.0), ("medium", 1.0), ("high", 2.0), ("ultra", 3.0)]),
        ] {
            for (text, level) in texts {
                assert_eq!(value(key, text), Some(level), "{key} {text}");
            }
            assert_eq!(value(key, "best"), None);
        }
        // Quality names mean nothing to an option with other choices.
        assert_eq!(value("world_height_shadow_quality", "3"), Some(1.0));
        assert_eq!(value("lod_scale", "high"), None);
    }
}
