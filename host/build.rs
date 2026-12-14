use std::{env, fs, path::PathBuf, process::Command};

// Rounded navy tile with a cyan-to-mint spectrum. Render each size separately.
fn icon(n: usize) -> Vec<u8> {
    let mut rgba = Vec::new();
    for y in 0..n {
        for x in 0..n {
            let mut sum = [0u32; 4];
            for j in 0..4 {
                for i in 0..4 {
                    let u = (x * 4 + i) as f32 + 0.5;
                    let v = (y * 4 + j) as f32 + 0.5;
                    let (u, v) = (u * 64. / n as f32, v * 64. / n as f32);
                    if ((u - 128.).abs().max(70.) - 70.).hypot((v - 128.).abs().max(70.) - 70.)
                        > 54.
                    {
                        continue;
                    }
                    let mut color = [10, (41. - v / 12.) as u32, (79. - v / 7.) as u32];
                    for (k, h) in [46., 98., 64., 162., 102., 62., 28.]
                        .into_iter()
                        .enumerate()
                    {
                        let dx = u - (38. + 30. * k as f32);
                        if dx.hypot(v - v.clamp(199. - h, 199.)) <= 10. {
                            color = [44 + 6 * k as u32, 174 + 13 * k as u32, 255 - 17 * k as u32];
                        }
                    }
                    for c in 0..3 {
                        sum[c] += color[c];
                    }
                    sum[3] += 1;
                }
            }
            let a = sum[3];
            for c in &sum[..3] {
                rgba.push((c / a.max(1)) as u8);
            }
            rgba.push(((a * 255 + 8) / 16) as u8);
        }
    }
    rgba
}
fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("app.rgba"), icon(256)).unwrap();
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    let sizes = [16usize, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut images = Vec::new();
    for n in sizes {
        let rgba = icon(n);
        let mask = n.div_ceil(32) * 4;
        let len = 40 + n * (n * 4 + mask);
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((len as u32).to_le_bytes());
        ico.extend(((6 + 16 * sizes.len() + images.len()) as u32).to_le_bytes());
        for v in [
            40,
            n as u32,
            2 * n as u32,
            0x200001,
            0,
            (4 * n * n) as u32,
            0,
            0,
            0,
            0,
        ] {
            images.extend(v.to_le_bytes());
        }
        let mut bits = vec![0; mask * n];
        for y in 0..n {
            for x in 0..n {
                let p = ((n - 1 - y) * n + x) * 4;
                images.extend([rgba[p + 2], rgba[p + 1], rgba[p], rgba[p + 3]]);
                if rgba[p + 3] == 0 {
                    bits[y * mask + x / 8] |= 128 >> (x % 8);
                }
            }
        }
        images.extend(bits);
    }
    ico.extend(images);
    fs::write(out.join("app.ico"), ico).unwrap();
    fs::write(out.join("app.rc"), "101 ICON \"app.ico\"\n").unwrap();
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let rc = fs::read_dir(sdk)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    assert!(
        Command::new(rc)
            .current_dir(&out)
            .args(["/nologo", "/fo", "app.res", "app.rc"])
            .status()
            .unwrap()
            .success()
    );
    println!(
        "cargo:rustc-link-arg-bin=cc2540-gui={}",
        out.join("app.res").display()
    );
}
