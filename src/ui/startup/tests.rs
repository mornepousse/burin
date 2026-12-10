//! Tests of the startup folder.

use super::*;

#[test]
fn every_way_of_drawing_is_tried_unless_one_is_asked_for() {
    assert_eq!(attempts(None), [Engine::Graphics, Engine::OpenGl, Engine::Software]);
    assert_eq!(attempts(Some("opengl")), [Engine::OpenGl]);
    assert!(attempts(Some("none")).is_empty());
}

#[test]
fn about_names_how_the_view_is_drawn() {
    assert_eq!(drawing_name("NVIDIA GeForce RTX 3060 (Vulkan, DiscreteGpu, driver 550.1)", false), "Vulkan");
    assert_eq!(drawing_name("Apple M2 (Metal, IntegratedGpu, driver )", false), "Metal");
    assert_eq!(drawing_name("Intel(R) UHD Graphics (Dx12, IntegratedGpu, driver 31.0)", false), "DirectX 12");
    assert_eq!(drawing_name("Mesa Intel(R) Xe Graphics (TGL GT2)", false), "OpenGL");
    assert_eq!(drawing_name("llvmpipe (LLVM 19.1.7, 256 bits)", false), "software drawing");
    assert_eq!(drawing_name("llvmpipe (Vulkan, Cpu, driver Mesa)", false), "software drawing");
    assert_eq!(drawing_name("", false), "OpenGL");
    assert_eq!(drawing_name("", true), "WebGL");
}

#[test]
fn each_way_of_drawing_chooses_its_renderer() {
    assert_eq!(crate::ui::desktop::options(Engine::OpenGl, Default::default()).renderer, eframe::Renderer::Glow);
    assert_eq!(crate::ui::desktop::options(Engine::Graphics, Default::default()).renderer, eframe::Renderer::Wgpu);
    assert_eq!(crate::ui::desktop::options(Engine::Software, Default::default()).renderer, eframe::Renderer::Wgpu);
}

#[test]
fn a_way_of_drawing_that_killed_the_program_is_avoided_next_time() {
    let v = "1.0";
    let clean = "Burin 1.0 on windows x86_64\nSystem: x\nTrying: graphics\nThe window is showing.\nDrawing: graphics\n";
    assert!(stopped_before(clean, v).is_empty());
    assert!(stopped_before("", v).is_empty());

    // Stopped while trying, and nothing said afterwards.
    let died = "Burin 1.0 on windows x86_64\nTrying: graphics\n";
    assert_eq!(stopped_before(died, v), [Engine::Graphics]);
    // A crash once it was drawing isn't to do with how it opened.
    assert!(stopped_before(
        "Burin 1.0 on windows x86_64\nTrying: opengl\nDrawing: opengl\nCrash outside the program's code: 0xc0000005\n",
        v
    )
    .is_empty());
    // An ordinary failure has already moved on to the next way.
    assert_eq!(
        stopped_before("Burin 1.0 on windows x86_64\nTrying: graphics\ngraphics: no adapter\nTrying: opengl\n", v),
        [Engine::OpenGl]
    );
    // Remembered from one start to the next, while the way that works goes on working.
    let later = "Burin 1.0 on windows x86_64\nAvoiding: graphics\nTrying: opengl\nDrawing: opengl\n";
    assert_eq!(stopped_before(later, v), [Engine::Graphics]);
    // Another version may have fixed it, and with all of them failed there is nothing to lose.
    assert!(stopped_before(died, "1.1").is_empty());
    let all = "Burin 1.0 on windows x86_64\nAvoiding: graphics\nAvoiding: opengl\nTrying: software\n";
    assert!(stopped_before(all, v).is_empty());
    // Whatever the version: what was being tried when it died while opening.
    assert_eq!(died_opening(died), Some(Engine::Graphics));
    assert_eq!(died_opening(later), None);
}

#[test]
fn the_message_says_why_and_what_to_do() {
    let text = failure_text(false, &["graphics: no adapter".to_string()]);
    assert!(text.contains("could not open") && text.contains("driver") && text.contains("graphics: no adapter"), "{text}");
    assert!(failure_text(true, &[]).contains("stopped unexpectedly"));
}
