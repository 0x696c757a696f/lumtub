// Asks DirectWrite how many lines a text takes at its own width and at that
// width less the last bits of an `f32`.
use windows::core::HSTRING;
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextLayout, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_EMERGENCY_BREAK,
};

fn metrics(layout: &IDWriteTextLayout) -> DWRITE_TEXT_METRICS {
    let mut m = DWRITE_TEXT_METRICS::default();
    let _ = unsafe { layout.GetMetrics(&mut m) };
    m
}

fn below(value: f32, steps: u32) -> f32 {
    f32::from_bits(value.to_bits() - steps)
}

fn main() -> windows::core::Result<()> {
    let factory: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
    for family in ["Microsoft YaHei UI", "Segoe UI", "No Such Font"] {
        for (size, weight) in [(12.0f32, 400), (13.0, 400), (14.0, 400), (14.0, 600)] {
            let format = unsafe {
                factory.CreateTextFormat(
                    &HSTRING::from(family),
                    None,
                    DWRITE_FONT_WEIGHT(weight),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    &HSTRING::from("zh-CN"),
                )?
            };
            unsafe { format.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK)? };
            for text in ["弹幕设置", "关闭弹幕", "更多设置", "播放列表", "Settings", "Playlists"] {
                let units: Vec<u16> = text.encode_utf16().collect();
                let layout = unsafe { factory.CreateTextLayout(&units, &format, 1.0e6, 1.0e6)? };
                let natural = metrics(&layout);
                let exact = natural.widthIncludingTrailingWhitespace;
                let whole = exact.ceil();
                let mut line = format!(
                    "{family} {size} w{weight} {text}: natural {exact:?} ({:#x}) lines {}",
                    exact.to_bits(),
                    natural.lineCount
                );
                for (name, width) in [
                    ("exact", exact),
                    ("whole", whole),
                    ("whole-1ulp", below(whole, 1)),
                    ("whole-2ulp", below(whole, 2)),
                    ("grid(whole-2ulp)", (below(whole, 2) * 1024.0).round() / 1024.0),
                    ("whole-0.5", whole - 0.5),
                ] {
                    unsafe { layout.SetMaxWidth(width)? };
                    let m = metrics(&layout);
                    line += &format!(" | {name} {width:?}: {} lines", m.lineCount);
                }
                println!("{line}");
            }
        }
    }
    Ok(())
}
