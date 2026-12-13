use super::*;
use image::{ImageFormat, Rgba, RgbaImage};
use std::{
    fs,
    io::{BufRead, BufReader, Write, repeat},
    net::TcpListener,
    thread,
};

const GREEN_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="96" height="20"><rect width="96" height="20" fill="lime"/></svg>"#;

fn scope(root: &Path, directory: PathBuf) -> Arc<Scope> {
    Arc::new(Scope {
        owner: 1u64.into(),
        root: root.to_owned(),
        directory,
    })
}

fn image_at(scope: &Arc<Scope>, uri: &str) -> Result<Arc<RenderImage>, &'static str> {
    load(&Key {
        scope: scope.clone(),
        uri: uri.to_owned().into(),
    })
}

#[test]
fn nested_document_loads_relative_png_and_svg_with_intrinsic_badge_size() {
    let project = tempfile::tempdir().unwrap();
    let docs = project.path().join("docs");
    fs::create_dir(&docs).unwrap();
    RgbaImage::from_pixel(32, 24, Rgba([255, 0, 0, 255]))
        .save_with_format(docs.join("ícone vermelho.png"), ImageFormat::Png)
        .unwrap();
    fs::write(project.path().join("badge.svg"), GREEN_SVG).unwrap();
    let scope = scope(project.path(), docs);

    let png = image_at(&scope, "./%C3%ADcone%20vermelho.png#description").unwrap();
    assert_eq!(png.size(0), gpui::size(32.into(), 24.into()));
    assert_eq!(&png.as_bytes(0).unwrap()[..4], &[0, 0, 255, 255]);
    let svg = image_at(&scope, "../badge.svg?version=1").unwrap();
    assert_eq!(svg.size(0), gpui::size(96.into(), 20.into()));
    assert_eq!(&svg.as_bytes(0).unwrap()[..4], &[0, 255, 0, 255]);
}

#[test]
fn wide_screenshots_keep_single_pixel_details() {
    let project = tempfile::tempdir().unwrap();
    let mut screenshot = RgbaImage::from_pixel(1920, 12, Rgba([255; 4]));
    screenshot.put_pixel(959, 6, Rgba([0, 0, 0, 255]));
    screenshot.save(project.path().join("screen.png")).unwrap();

    let scope = scope(project.path(), project.path().to_owned());
    let image = image_at(&scope, "screen.png").unwrap();
    assert_eq!(image.size(0), gpui::size(1920.into(), 12.into()));
    let offset = (6 * 1920 + 959) * 4;
    assert_eq!(&image.as_bytes(0).unwrap()[offset..offset + 4], &[0, 0, 0, 255]);
}

#[test]
fn local_image_resolution_rejects_project_escapes_and_other_schemes() {
    let outside = tempfile::tempdir().unwrap();
    let root = outside.path().join("project");
    let docs = root.join("docs");
    fs::create_dir_all(&docs).unwrap();
    let private = outside.path().join("private.svg");
    fs::write(&private, GREEN_SVG).unwrap();
    let scope = scope(&root, docs);

    assert!(image_at(&scope, "../../private.svg").is_err());
    assert!(image_at(&scope, "../%2e%2e/private.svg").is_err());
    assert!(image_at(&scope, "..%2f../private.svg").is_err());
    assert!(image_at(&scope, private.to_str().unwrap()).is_err());
    assert!(image_at(&scope, Url::from_file_path(private).unwrap().as_str()).is_err());
    assert!(image_at(&scope, "./image.svg%3Astream").is_err());
    assert!(image_at(&scope, "missing.svg").is_err());
}

#[test]
fn embedded_data_keeps_its_pixels_without_accessing_a_file() {
    let scope = scope(Path::new("project"), PathBuf::from("project/docs"));
    let uri = format!(
        "data:image/svg+xml,{}",
        percent_encoding::utf8_percent_encode(GREEN_SVG, percent_encoding::NON_ALPHANUMERIC)
    );
    assert_eq!(
        image_at(&scope, &uri).unwrap().size(0),
        gpui::size(96.into(), 20.into())
    );
    assert!(image_at(&scope, &uri.replace("image/svg+xml", "text/html")).is_err());
}

#[test]
fn successful_http_response_is_read_without_requiring_an_image_file_extension() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        for line in BufReader::new(&mut socket).lines() {
            if line.unwrap().is_empty() {
                break;
            }
        }
        write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: image/svg+xml\r\nContent-Length: {}\r\n\r\n{GREEN_SVG}", GREEN_SVG.len()).unwrap();
    });
    let agent: Agent = Agent::config_builder()
        .proxy(None)
        .timeout_global(Some(Duration::from_secs(2)))
        .build()
        .into();
    assert_eq!(
        download(&agent, &format!("http://{address}/badge?logo=rust")).unwrap(),
        GREEN_SVG.as_bytes()
    );
    server.join().unwrap();
}

#[test]
fn network_resolution_excludes_internal_addresses_and_keeps_public_addresses() {
    for address in [
        "127.0.0.1",
        "10.0.0.4",
        "169.254.169.254",
        "100.96.4.3",
        "::1",
        "::ffff:192.168.0.5",
        "fd00::1",
        "fe80::1",
    ] {
        assert!(!public_ip(address.parse().unwrap()), "accepted {address}");
    }
    for address in ["1.1.1.1", "2606:4700::1111"] {
        assert!(public_ip(address.parse().unwrap()), "rejected {address}");
    }
    let agent = Agent::with_parts(
        Agent::config_builder().proxy(None).build(),
        DefaultConnector::new(),
        PublicDns,
    );
    assert!(matches!(
        agent.get("http://127.0.0.1/").call(),
        Err(ureq::Error::HostNotFound)
    ));
}

#[test]
fn image_streams_larger_than_the_limit_are_rejected() {
    assert_eq!(
        read_image(repeat(1).take(MAX_BYTES as u64)).unwrap().len(),
        MAX_BYTES
    );
    assert_eq!(
        read_image(repeat(1).take(MAX_BYTES as u64 + 1)),
        Err(TOO_LARGE)
    );
}
