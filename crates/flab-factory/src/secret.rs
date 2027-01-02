//! What a line with a token, a key or a password looks like. Only forms that are known: no search
//! finds every secret. What is returned never has anything of the line in it.

use crate::address::has_password;

/// The known starts of tokens, with the shortest length of the whole token.
const STARTS: &[(&str, usize, &str)] = &[
    ("ghp_", 36, GITHUB),
    ("gho_", 36, GITHUB),
    ("ghu_", 36, GITHUB),
    ("ghs_", 36, GITHUB),
    ("ghr_", 36, GITHUB),
    ("github_pat_", 40, GITHUB),
    ("glpat-", 26, "looks like a GitLab token"),
    ("gldt-", 25, "looks like a GitLab token"),
    ("glrt-", 25, "looks like a GitLab token"),
    ("sk-", 40, "looks like the key of an AI service"),
    ("xoxa-", 30, SLACK),
    ("xoxb-", 30, SLACK),
    ("xoxp-", 30, SLACK),
    ("xoxs-", 30, SLACK),
    ("xapp-", 30, SLACK),
    ("AKIA", 20, AWS),
    ("ASIA", 20, AWS),
    ("AIza", 39, "looks like a Google API key"),
    ("ya29.", 30, "looks like a Google token"),
    ("sk_live_", 32, STRIPE),
    ("rk_live_", 32, STRIPE),
    ("npm_", 40, "looks like an npm token"),
    ("pypi-AgE", 40, "looks like a PyPI token"),
    ("hf_", 37, "looks like a Hugging Face token"),
    ("dop_v1_", 70, "looks like a DigitalOcean token"),
];
const GITHUB: &str = "looks like a GitHub token";
const SLACK: &str = "looks like a Slack token";
const AWS: &str = "looks like an AWS access key";
const STRIPE: &str = "looks like a Stripe key";
/// Names that a password or a token is often given.
const KEYS: [&str; 12] = [
    "password",
    "passwd",
    "passphrase",
    "secret",
    "token",
    "api_key",
    "api-key",
    "apikey",
    "access_key",
    "access-key",
    "private_key",
    "private-key",
];
/// "-----BEGIN " in base64, as a kubeconfig has it, and what comes after it if it isn't private.
const BEGIN: &str = "LS0tLS1CRUdJTiB";
const PUBLIC: [&str; 2] = ["DRVJU", "QVUJM"];

/// A token of a known form, a private key or an address with a password.
pub(crate) fn token_in_line(line: &str) -> Option<&'static str> {
    let is_part = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.';
    for word in line.split(|c| !is_part(c)) {
        let word = word.trim_matches('.');
        for (start, length, why) in STARTS {
            // A dot ends most of them.
            let token = match start.contains('.') {
                true => word,
                false => word.split('.').next().unwrap_or_default(),
            };
            // Words with `_` or `-` between them, such as a long name, have no digit.
            let is_words = |rest: &str| {
                rest.contains(['-', '_']) && !rest.bytes().any(|byte| byte.is_ascii_digit())
            };
            if token.starts_with(start)
                && token.len() >= *length
                && !is_words(&token[start.len()..])
            {
                return Some(why);
            }
        }
        if let Some(rest) = word.strip_prefix(BEGIN)
            && rest.len() >= 10
            && !PUBLIC.iter().any(|public| rest.starts_with(public))
        {
            return Some("is a private key in base64");
        }
        let parts: Vec<_> = word.split('.').collect();
        let long = |part: &&str| part.len() >= 10;
        if parts.len() == 3 && parts[0].starts_with("eyJ") && parts.iter().all(long) {
            return Some("looks like a signed token (JWT)");
        }
        if parts.len() == 3 && parts[0] == "SG" && parts[1].len() >= 20 && parts[2].len() >= 30 {
            return Some("looks like a SendGrid key");
        }
    }
    if line.contains("-----BEGIN ") && line.contains("PRIVATE KEY") {
        return Some("is a private key");
    }
    if line.contains("hooks.slack.com/services/T") || line.contains("discord.com/api/webhooks/") {
        return Some("is the address of a webhook, which anyone can post to");
    }
    // JSON can have a `\` in front of each `/`.
    let line = line.replace("\\/", "/");
    let mut words = line.split(|c: char| c.is_whitespace() || "\"'`<>()".contains(c));
    words
        .any(is_address_with_password)
        .then_some("is an address with a name or a password in it")
}

fn is_address_with_password(word: &str) -> bool {
    let Some((_, rest)) = word.split_once("://").filter(|_| has_password(word)) else {
        return false;
    };
    let user = rest.rsplit_once('@').map_or(rest, |(user, _)| user);
    let password = user.split_once(':').map_or(user, |(_, password)| password);
    // A place that is filled in later, such as `{token}`, is no password.
    !password.is_empty() && !password.starts_with(['{', '$', '*', '%']) && !user.contains('{')
}

/// Names of files that usually hold a secret, and their ends.
const PRIVATE_NAMES: &[&str] = &[
    ".envrc",
    ".git-credentials",
    ".netrc",
    ".npmrc",
    ".pgpass",
    ".pypirc",
    "credentials",
    "credentials.json",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
    "id_rsa",
    "kubeconfig",
    "secrets.json",
    "secrets.yaml",
    "secrets.yml",
    "token",
];
const PRIVATE_ENDS: &[&str] = &[
    ".env",
    ".jks",
    ".kdbx",
    ".key",
    ".keystore",
    ".p12",
    ".pem",
    ".pfx",
    ".ppk",
    ".tfvars",
    ".token",
];

/// Whether a file of this name, without its folder, usually holds a secret: an environment file, a
/// private key or a file with credentials. An `.env.example` or `.env.sample` doesn't.
pub fn is_private_name(name: &str) -> bool {
    let name = name.to_lowercase();
    if name.ends_with(".example") || name.ends_with(".sample") {
        return false;
    }
    PRIVATE_NAMES.contains(&name.as_str())
        || PRIVATE_ENDS.iter().any(|end| name.ends_with(end))
        || name.starts_with(".env.")
}

/// Also a value that is given to a name such as `password`, and a token sent as one. This can be
/// wrong more often than the known forms, so only what a person looks at afterwards uses it.
pub fn secret_in_line(line: &str) -> Option<&'static str> {
    token_in_line(line).or_else(|| {
        (is_sent(line) || is_given(line)).then_some("looks like it has a password or a token")
    })
}

/// Where in a line that [`secret_in_line`] found something the secret is, as byte ranges, so that a
/// page can hide it until a person wants to see it. The whole line if it can't tell.
pub fn hidden_in_line(line: &str) -> Vec<(usize, usize)> {
    let edge = |c: char| c.is_whitespace() || "\"'`<>(),;=&".contains(c);
    let mut hidden = Vec::new();
    let mut at = 0;
    for stretch in line.split_inclusive(edge) {
        let word = stretch.trim_end_matches(edge);
        let is_secret = token_in_line(word).is_some()
            || (word.contains("://") && word.contains("/services/T"))
            || word.contains("/api/webhooks/")
            || is_random(word, 12);
        if is_secret {
            hidden.push((at, at + word.len()));
        }
        at += stretch.len();
    }
    if hidden.is_empty() && !line.is_empty() {
        hidden.push((0, line.len()));
    }
    hidden
}

/// Whether this can be a secret and not a word, a name in code or a place for one.
fn is_random(value: &str, shortest: usize) -> bool {
    let lower = value.to_ascii_lowercase();
    value.len() >= shortest
        && value.bytes().any(|byte| byte.is_ascii_digit())
        && value.bytes().any(|byte| byte.is_ascii_alphabetic())
        && !value.starts_with(['$', '{', '<', '%', '/', '~', '.'])
        && !value.contains(['{', '(', ' ', '\t'])
        && !["...", "…", "example", "xxxx", "****"]
            .iter()
            .any(|word| lower.contains(word))
}

/// `Bearer` or `token` and then one.
fn is_sent(line: &str) -> bool {
    let mut words = line
        .split(|c: char| c.is_whitespace() || "\"'`,;".contains(c))
        .filter(|word| !word.is_empty())
        .peekable();
    let mut authorization = false;
    while let Some(word) = words.next() {
        let is_sign = word == "Bearer" || (authorization && ["token", "Basic"].contains(&word));
        authorization |= word.to_ascii_lowercase().starts_with("authorization");
        if is_sign && words.peek().is_some_and(|next| is_random(next, 20)) {
            return true;
        }
    }
    false
}

/// Such as `password = "…"`, `token: '…'` or `API_KEY=…`, also in a text of JSON inside of JSON.
fn is_given(line: &str) -> bool {
    if is_given_as_auth(line) {
        return true;
    }
    let lower = line.to_ascii_lowercase();
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    KEYS.iter().any(|key| {
        lower.match_indices(key).any(|(at, _)| {
            let rest = &line[at + key.len()..];
            let rest = rest.trim_start_matches(is_name);
            let rest = rest.trim_start_matches(['\\', '"', '\'']).trim_start();
            let Some(value) = rest.strip_prefix(['=', ':']) else {
                return false;
            };
            let value = value.trim_start().trim_start_matches('\\');
            let quote = value.chars().next().filter(|c| "\"'`".contains(*c));
            match quote {
                Some(quote) => value[1..]
                    .split_once(quote)
                    .is_some_and(|(value, _)| is_random(value, 12)),
                // Without quotes it ends where a word does, and doesn't look like code.
                None => {
                    let ends = |c: char| c.is_whitespace() || "\"'`,;&<>)".contains(c);
                    let value = value.split(ends).next().unwrap_or_default();
                    !value.contains('.') && is_random(value, 16)
                }
            }
        })
    })
}

/// The name and the password in the file of Docker, in base64: `"auth": "…"`.
fn is_given_as_auth(line: &str) -> bool {
    let line = line.replace('\\', "");
    line.match_indices("\"auth\"").any(|(at, name)| {
        let rest = line[at + name.len()..].trim_start();
        let value = rest.strip_prefix(':').map(str::trim_start);
        let value = value.and_then(|value| value.strip_prefix('"')?.split('"').next());
        value.is_some_and(|value| {
            let is_part = |c: char| c.is_ascii_alphanumeric() || "+/=".contains(c);
            value.len().is_multiple_of(4) && value.chars().all(is_part) && is_random(value, 12)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made up, and put together here, so that no search takes this file for a leak.
    fn made(start: &str, length: usize) -> String {
        let filler = "a1B2c3D4e5".repeat(length / 10 + 1);
        format!("{start}{}", &filler[..length - start.len()])
    }

    #[test]
    fn files_that_usually_hold_a_secret_are_known_by_their_name() {
        for name in [
            ".env",
            "prod.env",
            ".env.local",
            ".envrc",
            ".pypirc",
            "prod.tfvars",
        ] {
            assert!(is_private_name(name), "{name}");
        }
        for name in ["release.jks", "Work.PPK", "server.pem", "id_ed25519"] {
            assert!(is_private_name(name), "{name}");
        }
        for name in [
            ".env.example",
            "prod.tfvars.example",
            "environment.rs",
            "keys.md",
        ] {
            assert!(!is_private_name(name), "{name}");
        }
    }

    #[test]
    fn known_forms_are_found_and_not_repeated() {
        for (start, length, why) in STARTS {
            let token = made(start, *length);
            let found = secret_in_line(&format!("x = {token};"));
            assert_eq!(found, Some(*why), "{start}");
            assert!(!why.contains(&token[start.len()..]));
        }
        let jwt = [made("eyJ", 20), made("eyJ", 20), made("", 20)].join(".");
        for line in [
            jwt,
            ["-----BEGIN OPENSSH ", "PRIVATE KEY-----"].concat(),
            ["https://hooks.slack", ".com/services/T000/B000/abc"].concat(),
            ["https://robin:", "hunter2@code.example/x"].concat(),
            ["curl -H 'Authorization: Bearer ", &made("", 32), "'"].concat(),
            ["pass", "word = \"", &made("", 14), "\""].concat(),
            ["API_", "TOKEN=", &made("", 24)].concat(),
            ["  client_sec", "ret: '", &made("", 14), "'"].concat(),
        ] {
            assert!(secret_in_line(&line).is_some(), "{line}");
        }
    }

    #[test]
    fn a_secret_is_found_as_people_and_programs_write_it() {
        let value = made("", 24);
        // The start of a private key in base64, as in a kubeconfig.
        let key = ["LS0tLS1CRUdJ", "TiBSU0EgUFJJVkFURSBLRVktLS0tLQpNSUlF"].concat();
        for line in [
            [
                "  \"url\": \"https://code.example/x?tok",
                "en=",
                &value,
                "\",",
            ]
            .concat(),
            ["https://code.example/x?api_k", "ey=", &value, "&page=2.5"].concat(),
            ["\"body\": \"{\\\"tok", "en\\\": \\\"", &value, "\\\"}\","].concat(),
            ["TOK", "EN=", &value, " # of robin"].concat(),
            ["export TOK", "EN=", &value, "; run"].concat(),
            ["curl -H 'X-Api-K", "ey: ", &value, "' https://code.example"].concat(),
            ["https://robin:pa$", "$w0rd@code.example/x"].concat(),
            ["\"https:\\/\\/robin:", "hunter2@code.example\\/x\""].concat(),
            ["    client-key-data: ", &key].concat(),
            [
                "{\"auths\": {\"code.example\": {\"au",
                "th\": \"cm9iaW46aHVudGVyMg==\"}}}",
            ]
            .concat(),
        ] {
            assert!(secret_in_line(&line).is_some(), "{line}");
            assert!(!hidden_in_line(&line).is_empty(), "{line}");
        }
        for line in [
            "certificate-authority-data: LS0tLS1CRUdJTiBDRVJUSUZJQ0FURS0tLS0t",
            "https://${USER}:${PASSWORD}@code.example/x",
            "https://robin:$PASSWORD@code.example/x",
            "https://robin:***@code.example/x",
            "\"auth\": \"required\",",
        ] {
            assert_eq!(secret_in_line(line), None, "{line}");
        }
    }

    #[test]
    fn the_secret_is_what_is_hidden() {
        let token = made("ghp_", 36);
        for line in [
            format!("x = {token};"),
            format!("Authorization: Bearer {token}"),
            format!("{{\"token\": \"{token}\"}}"),
        ] {
            let hidden: String = hidden_in_line(&line)
                .iter()
                .map(|(from, to)| &line[*from..*to])
                .collect();
            assert_eq!(hidden, token, "{line}");
        }
        let line = ["-----BEGIN OPENSSH ", "PRIVATE KEY-----"].concat();
        assert_eq!(hidden_in_line(&line), [(0, line.len())]);
    }

    #[test]
    fn what_only_looks_a_bit_like_one_is_left() {
        for line in [
            "const token = settings.token;",
            "token: string",
            "secret: { server: '{server}', header: Authorization, form: 'token {}' }",
            "password = \"${PASSWORD}\"",
            "token_file: ~/.config/flab/forge-token",
            "Authorization: Bearer <your token>",
            "https://{token}@code.example/x",
            "git@code.example:acme/tasks.git",
            "sk-and-then-some-more-words-that-make-a-long-name-of-a-thing",
            "let ghp_variable = 1;",
            "const nextPageToken = response.next_page_token;",
            "// Bearer authentication-with-a-very-long-name",
        ] {
            assert_eq!(secret_in_line(line), None, "{line}");
        }
    }
}
