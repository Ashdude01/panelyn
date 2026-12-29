//! Validated input types. A value of one of these types has already been
//! checked, so the agent never sees unchecked text from the panel.

use serde::{Deserialize, Serialize};

macro_rules! checked_string {
    ($(#[$doc:meta])* $name:ident, $check:path) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = &'static str;
            fn try_from(value: String) -> Result<Self, Self::Error> {
                if $check(&value) {
                    Ok(Self(value))
                } else {
                    Err(concat!("invalid ", stringify!($name)))
                }
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}

checked_string!(
    /// Lower-case host name such as `meri-dukan.in`.
    Domain,
    is_domain
);
checked_string!(
    /// Path below a site's public folder. Empty means the folder itself.
    RelPath,
    is_rel_path
);
checked_string!(
    /// Database name chosen by the user; the agent adds its own prefix.
    DbName,
    is_db_name
);
checked_string!(
    /// Letters and digits only, so it needs no quoting anywhere.
    Secret,
    is_secret
);
checked_string!(
    /// `https://` repository address without credentials.
    GitUrl,
    is_git_url
);
checked_string!(Branch, is_branch);
checked_string!(
    /// Five cron fields.
    Schedule,
    is_schedule
);
checked_string!(
    /// One line that runs as the site's own user.
    CronCommand,
    is_cron_command
);

checked_string!(
    /// Container image such as `nginx:alpine` or `ghcr.io/owner/app:1.2`.
    ImageRef,
    is_image
);
checked_string!(
    /// Folder inside a container that keeps its data between deploys.
    MountPath,
    is_mount_path
);
checked_string!(EnvName, is_env_name);
checked_string!(EnvValue, is_env_value);

fn is_image(s: &str) -> bool {
    (1..=200).contains(&s.len())
        && s.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && !s.contains("..")
        && !s.contains("//")
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-/:".contains(&b))
}

fn is_mount_path(s: &str) -> bool {
    s.len() <= 200
        && s.len() > 1
        && s.starts_with('/')
        && s[1..].split('/').all(|p| !matches!(p, "" | "." | ".."))
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._/".contains(&b))
}

fn is_env_name(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.starts_with(|c: char| c.is_ascii_uppercase() || c == '_')
        && s.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

fn is_env_value(s: &str) -> bool {
    s.len() <= 1000 && !s.chars().any(char::is_control)
}

fn is_domain(s: &str) -> bool {
    let labels: Vec<&str> = s.split('.').collect();
    s.len() <= 100
        && labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        && labels
            .last()
            .is_some_and(|tld| tld.len() >= 2 && tld.bytes().any(|b| b.is_ascii_lowercase()))
}

fn is_rel_path(s: &str) -> bool {
    s.len() <= 1024
        && !s.starts_with('/')
        && !s.chars().any(char::is_control)
        && (s.is_empty() || s.split('/').all(|p| !matches!(p, "" | "." | "..")))
}

fn is_db_name(s: &str) -> bool {
    (1..=32).contains(&s.len())
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn is_secret(s: &str) -> bool {
    (16..=128).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn is_git_url(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or_default();
    s.len() <= 300
        && host.contains('.')
        && !host.starts_with('-')
        && rest.contains('/')
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~/".contains(&b))
}

fn is_branch(s: &str) -> bool {
    (1..=100).contains(&s.len())
        && !s.starts_with(['-', '/', '.'])
        && !s.contains("..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._/".contains(&b))
}

fn is_schedule(s: &str) -> bool {
    let fields: Vec<&str> = s.split(' ').collect();
    fields.len() == 5
        && fields.iter().all(|f| {
            !f.is_empty()
                && f.len() <= 40
                && f.bytes()
                    .all(|b| b.is_ascii_digit() || b"*/,-".contains(&b))
        })
}

fn is_cron_command(s: &str) -> bool {
    (1..=500).contains(&s.len()) && !s.chars().any(char::is_control) && s.trim() == s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(check: fn(&str) -> bool, good: &[&str], bad: &[&str]) {
        for s in good {
            assert!(check(s), "should accept {s:?}");
        }
        for s in bad {
            assert!(!check(s), "should reject {s:?}");
        }
    }

    #[test]
    fn hostile_values_are_rejected() {
        all(
            is_domain,
            &["meri-dukan.in", "a.b.co"],
            &[
                "", "in", "-a.in", "a..in", "a.in/..", "A.in", "a b.in", "a.in;id", "1.2.3.4",
            ],
        );
        all(
            is_rel_path,
            &["", "index.php", "a/b.txt", ".htaccess"],
            &["/etc/passwd", "..", "a/../b", "a//b", "./a", "a\n", "a\0"],
        );
        all(is_db_name, &["shop_1"], &["", "1a", "a-b", "a`;drop", "A"]);
        all(
            is_git_url,
            &["https://github.com/a/b.git"],
            &[
                "http://github.com/a/b",
                "file:///etc",
                "https://u:p@github.com/a/b",
                "https://-oProxyCommand/x",
                "ext::sh -c id",
                "https://localhost/a",
            ],
        );
        all(
            is_branch,
            &["main", "release/1.0"],
            &["-x", "a..b", "a b", ""],
        );
        all(
            is_schedule,
            &["*/5 * * * *"],
            &["* * * *", "@reboot", "* * * * *\nx"],
        );
        all(is_cron_command, &["php cron.php"], &["", "a\nb", " a"]);
        all(
            is_image,
            &["nginx:alpine", "ghcr.io/a/b:1.2"],
            &["", "-v/:/x", "a b", "A", "a/../b", "a;id"],
        );
        all(is_env_name, &["DB_HOST"], &["", "1A", "a", "A=B"]);
        all(
            is_mount_path,
            &["/data", "/var/lib/app"],
            &["", "/", "data", "/a/..", "/a:ro", "/a b"],
        );
        all(is_env_value, &["", "x y=z"], &["a\nB=1"]);
    }
}
