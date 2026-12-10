//! Phase 8 local build of `tests/fixtures/build-demo` with the installed Gradle.
//! Skipped (with a message) when Gradle or a JDK is missing.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use ummp_core::build::local::LocalBackend;
use ummp_core::build::logs::ErrorKind;
use ummp_core::build::report::score;
use ummp_core::build::{BuildBackend, BuildRequest, Stage, StageStatus};

fn have(tool: &str) -> bool {
    Command::new(tool).arg("--version").output().is_ok()
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/build-demo")
}

fn request(project: &Path) -> BuildRequest {
    BuildRequest {
        project: project.to_path_buf(),
        mod_name: "build-demo".into(),
        stages: vec![Stage::Build, Stage::Test, Stage::Server],
        java: None,
        java_home: None,
        timeout: Duration::from_mins(5),
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

#[test]
fn local_build_demo_all_pass() {
    if !have("gradle") {
        eprintln!("skipped: no gradle on PATH");
        return;
    }
    let work = tempfile::tempdir().unwrap();
    let backend = LocalBackend {
        workdir: work.path().to_path_buf(),
        gradle: None,
    };
    let o = backend.run(&request(&fixture())).unwrap();
    let statuses: Vec<_> = o.stages.iter().map(|s| s.status).collect();
    assert_eq!(statuses, vec![StageStatus::Passed; 3], "{o:#?}");
    assert_eq!(score(&o), (3, 3));
    assert!(o.workdir.starts_with(work.path()));
    assert!(o
        .workdir
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("build-demo-"));
    assert!(o.workdir.join("run/eula.txt").exists());
    assert!(
        !fixture().join("build").exists(),
        "source must stay untouched"
    );
    assert!(
        !fixture().join("run").exists(),
        "source must stay untouched"
    );
}

#[test]
fn compile_error_skips_later_stages() {
    if !have("gradle") {
        eprintln!("skipped: no gradle on PATH");
        return;
    }
    let src = tempfile::tempdir().unwrap();
    copy_dir(&fixture(), src.path());
    let file = src
        .path()
        .join("src/main/java/com/example/demo/DemoWidget.java");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("return 4;", "return 4")).unwrap();
    let work = tempfile::tempdir().unwrap();
    let backend = LocalBackend {
        workdir: work.path().to_path_buf(),
        gradle: None,
    };
    let o = backend.run(&request(src.path())).unwrap();
    assert_eq!(o.stages[0].status, StageStatus::Failed);
    assert_eq!(o.stages[1].status, StageStatus::Skipped);
    assert_eq!(o.stages[2].status, StageStatus::Skipped);
    let e = &o.stages[0].errors[0];
    assert_eq!(e.kind, ErrorKind::Compile);
    assert_eq!(
        e.file.as_deref(),
        Some("src/main/java/com/example/demo/DemoWidget.java")
    );
    assert_eq!(score(&o), (0, 1));
}

#[test]
fn missing_gradle_is_reported() {
    let work = tempfile::tempdir().unwrap();
    let backend = LocalBackend {
        workdir: work.path().to_path_buf(),
        gradle: Some(PathBuf::from("/nonexistent/bin/gradle")),
    };
    let o = backend.run(&request(&fixture())).unwrap();
    assert_eq!(o.stages[0].status, StageStatus::Failed);
    assert!(
        o.stages[0].errors[0].message.contains("no Gradle found"),
        "{:?}",
        o.stages[0].errors
    );
    assert_eq!(o.stages[2].status, StageStatus::Skipped);
}

/// Phase 15.D: the build runs with the JDK the JDK manager chose, and lists the jars.
#[cfg(unix)]
#[test]
fn chosen_java_home_is_used_and_jars_are_listed() {
    use std::os::unix::fs::PermissionsExt;
    let project = tempfile::tempdir().unwrap();
    std::fs::write(
        project.path().join("settings.gradle"),
        "rootProject.name = 'demo'\n",
    )
    .unwrap();
    let tools = tempfile::tempdir().unwrap();
    let gradle = tools.path().join("fake-gradle");
    // Records JAVA_HOME and produces a jar, like `gradle build` would.
    std::fs::write(
        &gradle,
        "#!/bin/sh\necho \"$JAVA_HOME\" > java_home.txt\nmkdir -p build/libs\necho jar > build/libs/demo-1.0.jar\necho src > build/libs/demo-1.0-sources.jar\n",
    )
    .unwrap();
    std::fs::set_permissions(&gradle, std::fs::Permissions::from_mode(0o755)).unwrap();
    let jdk = tools.path().join("jdk-21");
    std::fs::create_dir_all(&jdk).unwrap();

    let work = tempfile::tempdir().unwrap();
    let backend = LocalBackend {
        workdir: work.path().to_path_buf(),
        gradle: Some(gradle),
    };
    let mut req = request(project.path());
    req.stages = vec![Stage::Build];
    req.java = Some(21);
    req.java_home = Some(jdk.clone());
    // A script written by this test can be briefly "busy" while another test thread forks.
    let o = (0..5)
        .find_map(|_| match backend.run(&req) {
            Err(e) if format!("{e:?}").contains("ExecutableFileBusy") => {
                std::thread::sleep(std::time::Duration::from_millis(100));
                None
            }
            other => Some(other),
        })
        .unwrap()
        .unwrap();
    assert_eq!(o.stages[0].status, StageStatus::Passed, "{o:#?}");
    let used = std::fs::read_to_string(o.workdir.join("java_home.txt")).unwrap();
    assert_eq!(used.trim(), jdk.to_string_lossy());
    let jars = ummp_core::build::built_jars(&o.workdir);
    let names: Vec<_> = jars
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["demo-1.0.jar"], "sources jars are not the mod");
}
