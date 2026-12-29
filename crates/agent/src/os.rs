//! Differences between the supported Linux families.

use protocol::Service;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Ubuntu2404,
    AlmaLinux10,
}

impl Os {
    /// Reads the text of `/etc/os-release`. Anything untested is `None`.
    pub fn detect(os_release: &str) -> Option<Self> {
        let field = |key: &str| {
            os_release
                .lines()
                .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
                .map(|value| value.trim_matches('"'))
        };
        match (field("ID")?, field("VERSION_ID")?) {
            ("ubuntu", "24.04") => Some(Self::Ubuntu2404),
            ("almalinux", version) if version.split('.').next() == Some("10") => {
                Some(Self::AlmaLinux10)
            }
            _ => None,
        }
    }

    pub fn unit(self, service: Service) -> &'static str {
        match (self, service) {
            (_, Service::Nginx) => "nginx.service",
            (Self::Ubuntu2404, Service::PhpFpm) => "php8.3-fpm.service",
            (Self::AlmaLinux10, Service::PhpFpm) => "php-fpm.service",
        }
    }

    pub fn php_pool_dir(self) -> &'static str {
        match self {
            Self::Ubuntu2404 => "/etc/php/8.3/fpm/pool.d",
            Self::AlmaLinux10 => "/etc/php-fpm.d",
        }
    }

    pub fn php_fpm(self) -> &'static str {
        match self {
            Self::Ubuntu2404 => "/usr/sbin/php-fpm8.3",
            Self::AlmaLinux10 => "/usr/sbin/php-fpm",
        }
    }

    /// The account the web server's workers run as.
    pub fn web_user(self) -> &'static str {
        match self {
            Self::Ubuntu2404 => "www-data",
            Self::AlmaLinux10 => "nginx",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_only_tested_systems() {
        let ubuntu = "NAME=\"Ubuntu\"\nID=ubuntu\nVERSION_ID=\"24.04\"\n";
        let alma = "ID=\"almalinux\"\nVERSION_ID=\"10.1\"\n";
        assert_eq!(Os::detect(ubuntu), Some(Os::Ubuntu2404));
        assert_eq!(Os::detect(alma), Some(Os::AlmaLinux10));
        assert_eq!(Os::detect("ID=ubuntu\nVERSION_ID=\"22.04\"\n"), None);
        assert_eq!(Os::detect("ID=almalinux\nVERSION_ID=\"100\"\n"), None);
        assert_eq!(Os::detect(""), None);
    }
}
