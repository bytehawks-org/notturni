//! Modulo `git_sync`: configurazione (proprietario, validazione, protezione SSRF, token mai restituito)
//! and a real sync run against a local bare repository (requires `git` in the PATH).

mod common;

use axum::http::StatusCode;
use common::*;
use noct_core::security::secrets;
use serde_json::{Value, json};
use std::{path::Path, process::Command};
use uuid::Uuid;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git installato");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// A bare repository with `main` as default branch and a first commit; `seed = false` leaves it empty.
fn bare_repo(seed: bool) -> (std::path::PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("noct-gs-remote-{}", Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--bare", "-q", "-b", "main"]);
    let url = format!("file://{}", dir.display());
    if seed {
        let work = std::env::temp_dir().join(format!("noct-gs-seed-{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&work).unwrap();
        git(&work, &["init", "-q", "-b", "main"]);
        std::fs::write(work.join("README.md"), "# testi\n").unwrap();
        git(&work, &["add", "-A"]);
        git(&work, &["-c", "user.name=x", "-c", "user.email=x@example.com", "commit", "-q", "-m", "init"]);
        git(&work, &["push", "-q", &url, "main:main"]);
        let _ = std::fs::remove_dir_all(work);
    }
    (dir, url)
}

/// Fake `ssh` and `ssh-keyscan` to run the whole flow without an SSH server: the scanner prints a real
/// host key generated on the fly; `ssh` records the arguments, permissions and content of the files received, then runs the
/// remote command locally (the "server" is a bare repository on disk). Returns
/// `(ssh, keyscan, log_ssh, log_scan, host_key_line)`.
fn fake_ssh_tools() -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf, std::path::PathBuf, String) {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("noct-gs-fake-{}", Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["--version"]);
    assert!(
        Command::new("ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-f", "hostkey"])
            .current_dir(&dir)
            .status()
            .unwrap()
            .success()
    );
    let pubkey = std::fs::read_to_string(dir.join("hostkey.pub")).unwrap();
    let line = format!("127.0.0.1 {}", pubkey.split_whitespace().take(2).collect::<Vec<_>>().join(" "));
    let (log_ssh, log_scan) = (dir.join("ssh.log"), dir.join("scan.log"));
    let write = |name: &str, body: String| {
        let path = dir.join(name);
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    };
    let scan = write(
        "keyscan",
        format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\necho '# 127.0.0.1:22 SSH-2.0-fake'\necho '{line}'\n",
            log_scan.display()
        ),
    );
    let ssh = write(
        "ssh",
        format!(
            r#"#!/bin/sh
for a in "$@"; do last="$a"; done
prev=""
for a in "$@"; do
  [ "$prev" = "-i" ] && key="$a"
  case "$a" in UserKnownHostsFile=*) kh="${{a#UserKnownHostsFile=}}";; esac
  prev="$a"
done
{{ echo "ARGS: $*"; echo "KEYMODE: $(stat -c %a "$key")"; echo "KEY: $(head -1 "$key")"; echo "KNOWN: $(cat "$kh")"; }} >> '{}'
exec sh -c "$last"
"#,
            log_ssh.display()
        ),
    );
    (ssh, scan, log_ssh, log_scan, line)
}

async fn space(env: &Env, owner: Uuid, slug: &str, kind: &str) -> Uuid {
    let id = env.blog(slug, owner, "public").await;
    sqlx::query("UPDATE blogs SET kind = $2::space_kind WHERE id = $1")
        .bind(id)
        .bind(kind)
        .execute(&env.pool)
        .await
        .unwrap();
    id
}

async fn page(env: &Env, who: Uuid, blog: &str, slug: &str, extra: Value, publish: bool) -> Value {
    let mut body = json!({"slug": slug, "title": format!("Pagina {slug}"), "content": format!("testo di {slug}")});
    body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    let (s, p) = env.post(&format!("/blogs/{blog}/posts"), Some(who), body).await;
    assert_eq!(s, StatusCode::CREATED, "{p}");
    if publish {
        let (s, b) = env.post(&format!("/posts/{}/publish", p["id"].as_str().unwrap()), Some(who), json!({})).await;
        assert_eq!(s, StatusCode::OK, "{b}");
    }
    p
}

async fn config_id(env: &Env, blog: Uuid) -> Uuid {
    sqlx::query_scalar("SELECT id FROM git_sync_configs WHERE blog_id = $1")
        .bind(blog)
        .fetch_one(&env.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn configuration_is_owner_only_validated_and_never_leaks_the_token() {
    let env = setup(&["git_sync"], &[]).await;
    let anna = env.user("anna", "utente").await;
    let bruno = env.user("bruno", "utente").await;
    let blog = space(&env, anna, "guida", "wiki").await;
    env.member(blog, bruno, "co_autore").await;
    let url = "/blogs/guida/git-sync";

    assert_eq!(env.get(url, None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(env.get(url, Some(bruno)).await.0, StatusCode::FORBIDDEN, "nemmeno un co-autore");
    let (s, c) = env.get(url, Some(anna)).await;
    assert_eq!((s, c["configured"].clone()), (StatusCode::OK, json!(false)));

    // SSRF protection and URLs not allowed (here `allow_private_hosts` is off)
    for bad in [
        "https://localhost/a/b.git",
        "https://127.0.0.1/a/b.git",
        "https://169.254.169.254/latest",
        "https://[::1]/a/b.git",
        "http://github.com/a/b.git",
        "ssh://git@github.com/a/b.git",
        "file:///tmp/repo",
        "https://user:pw@github.com/a/b.git",
    ] {
        let body = json!({"remote_url": bad, "secret": "tok"});
        let (s, b) = env.put(url, Some(anna), body).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{bad}: {b}");
    }
    let (s, _) = env
        .put(url, Some(anna), json!({"remote_url": "https://8.8.8.8/a/b.git", "secret": "tok", "branch": "a..b"}))
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "branch non valido");
    let (s, b) = env.put(url, Some(anna), json!({"remote_url": "https://8.8.8.8/a/b.git"})).await;
    assert_eq!((s, detail(&b).contains("obbligatorio")), (StatusCode::BAD_REQUEST, true), "{b}");
    let (s, _) =
        env.put(url, Some(anna), json!({"remote_url": "https://8.8.8.8/a/b.git", "secret": " con spazi "})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_eq!(
        env.put(url, Some(bruno), json!({"remote_url": "https://8.8.8.8/a/b.git", "secret": "t"})).await.0,
        StatusCode::FORBIDDEN
    );

    let ok = json!({"remote_url": "https://8.8.8.8/anna/testi.git", "secret": "ghp_supersegreto"});
    let (s, c) = env.put(url, Some(anna), ok).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    assert_eq!(
        (c["configured"].clone(), c["branch"].clone(), c["username"].clone()),
        (json!(true), json!("notturni-backup"), json!("git"))
    );
    assert_eq!(c["has_secret"], true);
    assert!(!c.to_string().contains("ghp_supersegreto") && c.get("secret").is_none());
    let stored: String = sqlx::query_scalar("SELECT secret FROM git_sync_configs").fetch_one(&env.pool).await.unwrap();
    assert!(stored.starts_with("enc:v1:") && !stored.contains("ghp_"), "il token è cifrato a riposo");

    // the token stays if it is not sent again; changing the branch resets the result
    let (s, c) =
        env.put(url, Some(anna), json!({"remote_url": "https://8.8.8.8/anna/testi.git", "branch": "altro"})).await;
    assert_eq!((s, c["branch"].clone(), c["has_secret"].clone()), (StatusCode::OK, json!("altro"), json!(true)), "{c}");

    // audit, esportazione e rimozione
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'git_sync.configured'")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(n, 2);
    assert_eq!(env.delete(url, Some(bruno)).await, StatusCode::FORBIDDEN);
    assert_eq!(env.delete(url, Some(anna)).await, StatusCode::NO_CONTENT);
    assert_eq!(env.delete(url, Some(anna)).await, StatusCode::NOT_FOUND);
    assert_eq!(env.get(url, Some(anna)).await.1["configured"], false);
    env.teardown().await;
}

#[tokio::test]
async fn a_sync_exports_the_tree_to_a_dedicated_branch_and_skips_unchanged_runs() {
    let env = setup(&["wiki", "git_sync"], &[("NOCT_GIT_SYNC_ALLOW_PRIVATE", "true")]).await;
    let anna = env.user("anna", "utente").await;
    let blog = space(&env, anna, "guida", "wiki").await;
    let intro = page(&env, anna, "guida", "intro", json!({}), true).await;
    page(&env, anna, "guida", "install", json!({"parent_id": intro["id"]}), true).await;
    page(&env, anna, "guida", "bozza", json!({}), false).await;

    let (remote, remote_url) = bare_repo(true);
    let url = "/blogs/guida/git-sync";
    let (s, c) = env.put(url, Some(anna), json!({"remote_url": remote_url, "secret": "tok", "branch": "backup"})).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    let id = config_id(&env, blog).await;

    // the start request enqueues a job (the execution belongs to the worker)
    let queued = || async {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM noct_outbox WHERE subject = 'git_sync.run'")
            .fetch_one(&env.pool)
            .await
            .unwrap()
    };
    assert_eq!(env.post(&format!("{url}/run"), Some(anna), json!({})).await.0, StatusCode::ACCEPTED);
    assert_eq!(queued().await, 1);

    noct_git_sync::sync::run(&env.state, id, false).await.unwrap();
    let (_, c) = env.get(url, Some(anna)).await;
    assert_eq!(
        (c["last_status"].clone(), c["last_pages"].clone(), c["last_error"].clone()),
        (json!("ok"), json!(2), Value::Null),
        "{c}"
    );
    let commit = c["last_commit"].as_str().unwrap().to_string();

    // the branch contains the tree (without the draft) and the marker; the default branch was not touched
    let files = git(&remote, &["ls-tree", "-r", "--name-only", "backup"]);
    assert_eq!(files.lines().collect::<Vec<_>>(), [".notturni.json", "it/intro/index.md", "it/intro/install.md"]);
    assert_eq!(git(&remote, &["rev-parse", "backup"]).trim(), commit);
    assert_eq!(git(&remote, &["rev-list", "--count", "main"]).trim(), "1", "main non è stato toccato");
    let page = git(&remote, &["show", "backup:it/intro/install.md"]);
    assert!(page.starts_with("---\ntitle: \"Pagina install\"\n") && page.contains("parent: \"intro\"\n"), "{page}");
    assert!(page.ends_with("---\n\ntesto di install\n"), "{page}");
    assert!(!page.contains("tok"), "il token non finisce nei file");

    // nothing new: no network access, no new commit
    noct_git_sync::sync::run(&env.state, id, false).await.unwrap();
    let (_, c) = env.get(url, Some(anna)).await;
    assert_eq!((c["last_status"].clone(), c["last_commit"].clone()), (json!("unchanged"), json!(commit)));
    // forcing, the repository is already aligned: still no commit
    noct_git_sync::sync::run(&env.state, id, true).await.unwrap();
    assert_eq!(git(&remote, &["rev-list", "--count", "backup"]).trim(), "1");

    // a change produces a second commit; a deleted page disappears from the branch
    let (s, _) = env
        .patch(&format!("/posts/{}", intro["id"].as_str().unwrap()), Some(anna), json!({"content": "nuovo testo"}))
        .await;
    assert_eq!(s, StatusCode::OK);
    noct_git_sync::sync::run(&env.state, id, false).await.unwrap();
    assert_eq!(git(&remote, &["rev-list", "--count", "backup"]).trim(), "2");
    assert!(git(&remote, &["show", "backup:it/intro/index.md"]).contains("nuovo testo"));

    // drafts are included only when requested
    let (s, _) = env.put(url, Some(anna), json!({"remote_url": remote_url, "include_drafts": true})).await;
    assert_eq!(s, StatusCode::OK);
    noct_git_sync::sync::run(&env.state, id, false).await.unwrap();
    let (_, c) = env.get(url, Some(anna)).await;
    assert_eq!((c["last_status"].clone(), c["last_error"].clone()), (json!("ok"), Value::Null), "{c}");
    let tree = git(&remote, &["ls-tree", "-r", "--name-only", "backup"]);
    assert!(tree.contains("it/bozza.md"), "{tree}");

    let audited: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'git_sync.run'")
        .fetch_one(&env.pool)
        .await
        .unwrap();
    assert_eq!(audited, 5);
    let _ = std::fs::remove_dir_all(remote);
    env.teardown().await;
}

#[tokio::test]
async fn a_token_sealed_before_the_dedicated_key_still_syncs() {
    let env = setup(
        &["git_sync", "auth_mfa"],
        &[("NOCT_GIT_SYNC_ALLOW_PRIVATE", "true"), ("NOCT_SECRETS_KEY", "chiave-dedicata-di-prova-0123456789abcdef")],
    )
    .await;
    let anna = env.user("anna", "utente").await;
    let blog = space(&env, anna, "diario", "blog").await;
    page(&env, anna, "diario", "primo", json!({}), true).await;
    let (remote, remote_url) = bare_repo(true);
    let body = json!({"remote_url": remote_url, "secret": "tok", "branch": "backup"});
    let (s, c) = env.put("/blogs/diario/git-sync", Some(anna), body).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    let id = config_id(&env, blog).await;
    let legacy = secrets::seal(&secrets::derive_key(None, &env.state.config.jwt_secret), "tok");
    sqlx::query("UPDATE git_sync_configs SET secret = $1").bind(legacy).execute(&env.pool).await.unwrap();
    noct_git_sync::sync::run(&env.state, id, false).await.unwrap();
    let (_, c) = env.get("/blogs/diario/git-sync", Some(anna)).await;
    assert_eq!((c["last_status"].clone(), c["last_error"].clone()), (json!("ok"), Value::Null), "{c}");
    let _ = std::fs::remove_dir_all(remote);
    env.teardown().await;
}

#[tokio::test]
async fn unsafe_targets_are_refused_and_recorded() {
    let env = setup(&["git_sync"], &[("NOCT_GIT_SYNC_ALLOW_PRIVATE", "true")]).await;
    let anna = env.user("anna", "utente").await;
    let blog = space(&env, anna, "diario", "blog").await;
    page(&env, anna, "diario", "primo", json!({}), true).await;
    let url = "/blogs/diario/git-sync";

    // an empty repository is not used: its default branch cannot be determined
    let (empty, empty_url) = bare_repo(false);
    env.put(url, Some(anna), json!({"remote_url": empty_url, "secret": "tok", "branch": "backup"})).await;
    let id = config_id(&env, blog).await;
    noct_git_sync::sync::run(&env.state, id, false).await.unwrap();
    let (_, c) = env.get(url, Some(anna)).await;
    assert!(c["last_error"].as_str().unwrap().contains("vuoto"), "{c}");
    let _ = std::fs::remove_dir_all(empty);

    let (remote, remote_url) = bare_repo(true);

    // the default branch of the repository is not touched
    env.put(url, Some(anna), json!({"remote_url": remote_url, "branch": "main"})).await;
    noct_git_sync::sync::run(&env.state, id, false).await.unwrap();
    let (_, c) = env.get(url, Some(anna)).await;
    assert_eq!(c["last_status"], "error");
    assert!(c["last_error"].as_str().unwrap().contains("predefinito"), "{c}");
    assert_eq!(git(&remote, &["rev-list", "--count", "main"]).trim(), "1", "nulla è stato scritto");

    // an existing branch not created by Notturni is not overwritten
    let work = std::env::temp_dir().join(format!("noct-gs-work-{}", Uuid::new_v4().simple()));
    std::fs::create_dir_all(&work).unwrap();
    git(&work, &["init", "-q", "-b", "altrui"]);
    std::fs::write(work.join("codice.rs"), "fn main() {}").unwrap();
    git(&work, &["add", "-A"]);
    git(&work, &["-c", "user.name=x", "-c", "user.email=x@example.com", "commit", "-q", "-m", "x"]);
    git(&work, &["push", "-q", &remote_url, "altrui:altrui"]);
    env.put(url, Some(anna), json!({"remote_url": remote_url, "branch": "altrui"})).await;
    noct_git_sync::sync::run(&env.state, id, false).await.unwrap();
    let (_, c) = env.get(url, Some(anna)).await;
    assert!(c["last_error"].as_str().unwrap().contains("non è stato creato da Notturni"), "{c}");
    assert_eq!(git(&remote, &["ls-tree", "-r", "--name-only", "altrui"]).trim(), "codice.rs");

    // disattivata: nessun giro
    env.put(url, Some(anna), json!({"remote_url": remote_url, "branch": "backup", "enabled": false})).await;
    assert_eq!(env.post(&format!("{url}/run"), Some(anna), json!({})).await.0, StatusCode::BAD_REQUEST);
    noct_git_sync::sync::run(&env.state, id, false).await.unwrap();
    assert!(git(&remote, &["branch", "--list", "backup"]).trim().is_empty());
    let _ = std::fs::remove_dir_all(remote);
    let _ = std::fs::remove_dir_all(work);
    env.teardown().await;
}

#[tokio::test]
async fn ssh_mode_generates_a_deploy_key_pins_the_host_key_and_pushes_over_ssh() {
    let (ssh, keyscan, ssh_log, scan_log, host_line) = fake_ssh_tools();
    let (ssh_s, scan_s) = (ssh.display().to_string(), keyscan.display().to_string());
    let env = setup(
        &["git_sync"],
        &[
            ("NOCT_GIT_SYNC_ALLOW_PRIVATE", "true"),
            ("NOCT_GIT_SYNC_SSH_BIN", &ssh_s),
            ("NOCT_GIT_SYNC_KEYSCAN_BIN", &scan_s),
        ],
    )
    .await;
    let anna = env.user("anna", "utente").await;
    let blog = space(&env, anna, "guida", "blog").await;
    page(&env, anna, "guida", "primo", json!({}), true).await;
    let (remote, _) = bare_repo(true);
    let ssh_url = format!("ssh://git@127.0.0.1{}", remote.display());
    let url = "/blogs/guida/git-sync";
    let scans = || std::fs::read_to_string(&scan_log).map(|t| t.lines().count()).unwrap_or(0);

    // the token has nothing to do with SSH; the expected fingerprint must match the one received
    let (s, b) =
        env.put(url, Some(anna), json!({"remote_url": ssh_url, "auth_method": "ssh", "secret": "ghp_x"})).await;
    assert_eq!((s, detail(&b).contains("genera la piattaforma")), (StatusCode::BAD_REQUEST, true), "{b}");
    let (s, b) = env
        .put(
            url,
            Some(anna),
            json!({"remote_url": ssh_url, "auth_method": "ssh", "host_fingerprint": "SHA256:sbagliata"}),
        )
        .await;
    assert_eq!((s, detail(&b).contains("non corrisponde")), (StatusCode::BAD_REQUEST, true), "{b}");
    let (s, _) =
        env.put(url, Some(anna), json!({"remote_url": "https://github.com/a/b.git", "auth_method": "ssh"})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "un indirizzo https non è un indirizzo SSH");
    assert_eq!(env.get(url, Some(anna)).await.1["configured"], false, "nulla è stato salvato");
    let base = scans();

    let (s, c) = env
        .put(
            url,
            Some(anna),
            json!({"remote_url": ssh_url, "auth_method": "ssh", "branch": "backup", "username": "git"}),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{c}");
    let public = c["ssh_public_key"].as_str().unwrap().to_string();
    assert!(public.starts_with("ssh-ed25519 ") && public.ends_with(" notturni-guida"), "{public}");
    assert_eq!((c["auth_method"].clone(), c["has_secret"].clone()), (json!("ssh"), json!(true)));
    let prints = c["ssh_host_fingerprints"].as_array().unwrap();
    assert_eq!(prints.len(), 1);
    let fingerprint = prints[0].as_str().unwrap().to_string();
    assert!(fingerprint.starts_with("SHA256:"));
    assert!(!c.to_string().contains("PRIVATE KEY"), "la chiave privata non esce mai");
    let stored: String = sqlx::query_scalar("SELECT secret FROM git_sync_configs").fetch_one(&env.pool).await.unwrap();
    assert!(stored.starts_with("enc:v1:") && !stored.contains("OPENSSH"), "la chiave privata è cifrata a riposo");
    assert_eq!(scans(), base + 1);

    // saving the same host again does not regenerate the key nor reread the host; with the right fingerprint it is accepted
    let (s, c2) = env.put(url, Some(anna), json!({"remote_url": ssh_url, "include_drafts": false})).await;
    assert_eq!((s, c2["ssh_public_key"].as_str()), (StatusCode::OK, Some(public.as_str())), "{c2}");
    assert_eq!(scans(), base + 1, "host invariato: nessuna nuova scansione");
    let (s, _) = env.put(url, Some(anna), json!({"remote_url": ssh_url, "host_fingerprint": fingerprint})).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(scans(), base + 2, "un'impronta attesa forza la verifica");

    // the run: 0600 key decrypted only for the process, host key pinned, normal push to the dedicated branch
    let id = config_id(&env, blog).await;
    noct_git_sync::sync::run(&env.state, id, false).await.unwrap();
    let (_, c) = env.get(url, Some(anna)).await;
    assert_eq!((c["last_status"].clone(), c["last_error"].clone()), (json!("ok"), Value::Null), "{c}");
    assert_eq!(
        git(&remote, &["ls-tree", "-r", "--name-only", "backup"]).lines().collect::<Vec<_>>(),
        [".notturni.json", "it/primo.md"]
    );
    assert_eq!(git(&remote, &["rev-list", "--count", "main"]).trim(), "1", "main non è stato toccato");
    let log = std::fs::read_to_string(&ssh_log).unwrap();
    for needle in [
        "StrictHostKeyChecking=yes",
        "IdentitiesOnly=yes",
        "BatchMode=yes",
        "-F /dev/null",
        "KEYMODE: 600",
        "KEY: -----BEGIN OPENSSH PRIVATE KEY-----",
        &format!("KNOWN: {host_line}"),
    ] {
        assert!(log.contains(needle), "manca `{needle}` in:\n{log}");
    }
    assert!(!log.contains("accept-new") && !log.contains("StrictHostKeyChecking=no"));
    let key_path =
        log.split(" -i ").nth(1).and_then(|t| t.split_whitespace().next()).expect("percorso della chiave nel log");
    assert!(
        key_path.contains("noct-git-sync-") && !Path::new(key_path).exists(),
        "la chiave decifrata è stata rimossa: {key_path}"
    );

    // regenerating changes the key and makes it resend; going back to HTTPS asks for a token and forgets the key
    let (s, c) = env.put(url, Some(anna), json!({"remote_url": ssh_url, "regenerate_key": true})).await;
    assert_eq!(s, StatusCode::OK);
    assert_ne!(c["ssh_public_key"].as_str().unwrap(), public);
    assert_eq!(c["last_status"], Value::Null, "esito azzerato: va rinviato");
    let (s, b) =
        env.put(url, Some(anna), json!({"remote_url": "https://8.8.8.8/a/b.git", "auth_method": "https"})).await;
    assert_eq!((s, detail(&b).contains("obbligatorio")), (StatusCode::BAD_REQUEST, true), "{b}");
    let (s, c) = env
        .put(
            url,
            Some(anna),
            json!({"remote_url": "https://8.8.8.8/a/b.git", "auth_method": "https", "secret": "ghp_x"}),
        )
        .await;
    assert_eq!(
        (s, c["ssh_public_key"].clone(), c["ssh_host_fingerprints"].clone()),
        (StatusCode::OK, Value::Null, json!([])),
        "{c}"
    );
    let _ = std::fs::remove_dir_all(remote);
    env.teardown().await;
}

#[tokio::test]
async fn ssh_remotes_are_normalized_and_blocked_on_private_hosts_in_production() {
    let (ssh, keyscan, _, _, _) = fake_ssh_tools();
    let (ssh_s, scan_s) = (ssh.display().to_string(), keyscan.display().to_string());
    let env = setup(&["git_sync"], &[("NOCT_GIT_SYNC_SSH_BIN", &ssh_s), ("NOCT_GIT_SYNC_KEYSCAN_BIN", &scan_s)]).await;
    let anna = env.user("anna", "utente").await;
    space(&env, anna, "guida", "blog").await;
    let url = "/blogs/guida/git-sync";
    for bad in [
        "git@127.0.0.1:a/b.git",
        "ssh://git@localhost/a/b.git",
        "ssh://git@169.254.169.254/a/b.git",
        "ssh://git@[::1]/a/b",
    ] {
        let (s, b) = env.put(url, Some(anna), json!({"remote_url": bad, "auth_method": "ssh"})).await;
        assert_eq!((s, detail(&b).contains("raggiungibile")), (StatusCode::BAD_REQUEST, true), "{bad}: {b}");
    }
    let (s, c) =
        env.put(url, Some(anna), json!({"remote_url": "git@8.8.8.8:anna/testi.git", "auth_method": "ssh"})).await;
    assert_eq!((s, c["remote_url"].clone()), (StatusCode::OK, json!("ssh://git@8.8.8.8/anna/testi.git")), "{c}");
    env.teardown().await;
}

#[tokio::test]
async fn known_host_fingerprints_are_seeded_admin_managed_and_enforced() {
    let (ssh, keyscan, _, _, host_line) = fake_ssh_tools();
    let (ssh_s, scan_s) = (ssh.display().to_string(), keyscan.display().to_string());
    let env = setup(
        &["git_sync"],
        &[
            ("NOCT_GIT_SYNC_ALLOW_PRIVATE", "true"),
            ("NOCT_GIT_SYNC_SSH_BIN", &ssh_s),
            ("NOCT_GIT_SYNC_KEYSCAN_BIN", &scan_s),
        ],
    )
    .await;
    let root = env.user("root", "super_admin").await;
    let anna = env.user("anna", "utente").await;
    let admin = env.user("ada", "amministratore").await;
    space(&env, anna, "guida", "blog").await;
    let known = "/admin/git-sync/known-hosts";

    // only the Super Admin; GitHub and GitLab.com come from the migration
    assert_eq!(env.get(known, Some(anna)).await.0, StatusCode::FORBIDDEN);
    assert_eq!(env.get(known, Some(admin)).await.0, StatusCode::FORBIDDEN);
    let (s, list) = env.get(known, Some(root)).await;
    assert_eq!(s, StatusCode::OK);
    let hosts: Vec<_> = list.as_array().unwrap().iter().map(|h| h["host"].as_str().unwrap()).collect();
    assert_eq!(hosts, ["github.com", "gitlab.com"]);
    assert_eq!(list[0]["fingerprints"].as_array().unwrap().len(), 3);

    // a known host: the detected keys are pinned only if they have an expected fingerprint. The fake host presents
    // an unknown key → refused, nothing is saved
    let ssh_url = "ssh://git@127.0.0.1/srv/repo.git";
    let url = "/blogs/guida/git-sync";
    let rogue = "SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    let put =
        |fp: Vec<&str>| env.put(known, Some(root), json!({"host": "127.0.0.1", "fingerprints": fp, "note": "test"}));
    let (s, _) = put(vec![rogue]).await;
    assert_eq!(s, StatusCode::OK);
    let (s, b) = env.put(url, Some(anna), json!({"remote_url": ssh_url, "auth_method": "ssh"})).await;
    assert_eq!((s, detail(&b).contains("non corrispondono")), (StatusCode::BAD_REQUEST, true), "{b}");
    assert_eq!(env.get(url, Some(anna)).await.1["configured"], false);

    // the administrator updates the list with the real fingerprint: now the configuration passes
    let real = ssh_fingerprint_of(&host_line);
    let (s, h) = put(vec![&real, rogue]).await;
    assert_eq!((s, h["fingerprints"].as_array().unwrap().len()), (StatusCode::OK, 2), "{h}");
    let (s, c) = env.put(url, Some(anna), json!({"remote_url": ssh_url, "auth_method": "ssh"})).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    assert_eq!(c["ssh_host_fingerprints"], json!([real]), "si fissano solo le chiavi attese");

    // validation and removal, with audit
    for bad in [
        json!({"host": "", "fingerprints": [real]}),
        json!({"host": "a b", "fingerprints": [real]}),
        json!({"host": "x.example.com", "fingerprints": []}),
        json!({"host": "x.example.com", "fingerprints": ["SHA256:corta"]}),
        json!({"host": "x.example.com", "port": 0, "fingerprints": [real]}),
    ] {
        assert_eq!(env.put(known, Some(root), bad.clone()).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }
    assert_eq!(
        env.put(known, Some(anna), json!({"host": "x.example.com", "fingerprints": [real]})).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(env.delete(&format!("{known}/127.0.0.1/22"), Some(anna)).await, StatusCode::FORBIDDEN);
    assert_eq!(env.delete(&format!("{known}/127.0.0.1/22"), Some(root)).await, StatusCode::NO_CONTENT);
    assert_eq!(env.delete(&format!("{known}/127.0.0.1/22"), Some(root)).await, StatusCode::NOT_FOUND);
    let mut actions: Vec<String> =
        sqlx::query_scalar("SELECT action FROM audit_log WHERE action LIKE 'git_sync.known_host%' ORDER BY action")
            .fetch_all(&env.pool)
            .await
            .unwrap();
    actions.sort();
    assert_eq!(actions, ["git_sync.known_host_removed", "git_sync.known_host_saved", "git_sync.known_host_saved"]);
    env.teardown().await;
}

/// `SHA256:…` fingerprint of a `host key-type key` line, computed by `ssh-keygen`.
fn ssh_fingerprint_of(line: &str) -> String {
    let file = std::env::temp_dir().join(format!("noct-gs-fp-{}", Uuid::new_v4().simple()));
    std::fs::write(&file, format!("{line}\n")).unwrap();
    let out = git_free_output("ssh-keygen", &["-l", "-E", "sha256", "-f", &file.display().to_string()]);
    let _ = std::fs::remove_file(file);
    out.split_whitespace().nth(1).unwrap().to_string()
}

fn git_free_output(bin: &str, args: &[&str]) -> String {
    let out = Command::new(bin).args(args).output().unwrap();
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout).into_owned()
}
