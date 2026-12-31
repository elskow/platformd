#![allow(
    dead_code,
    unreachable_pub,
    reason = "shared support is compiled into every test binary, each using its own subset"
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const EXPIRED_CERT: &str = "-----BEGIN CERTIFICATE-----
MIIDQDCCAiigAwIBAgIUDckTUXe57GymMyjDbAOhNT62gMYwDQYJKoZIhvcNAQEL
BQAwHzEdMBsGA1UEAwwUZXhwaXJlZC5leGFtcGxlLnRlc3QwHhcNMjAwMTAxMDAw
MDAwWhcNMjAwMTAyMDAwMDAwWjAfMR0wGwYDVQQDDBRleHBpcmVkLmV4YW1wbGUu
dGVzdDCCASIwDQYJKoZIhvcNAQEBBQADggEPADCCAQoCggEBAOL6qfLh4GJZCHve
JyVUlkw30qn3cftYpSrDCcC9UBWKfCcLrfMaDnjiAmyKDL1rMHFH/0TrF1yPctem
Rfb0B0ji8HbGyCofQC3/Gib+Q0Ip1inTtSNO69LxbboZv5UnhJIN6DNrwB5HKho7
+ZLdtzd7ExQiHe9zeftvybByztzSOF4ij207/mCaVa7XROfiTr8i9MgGMoQsXwJ/
BZJhsXSaq8M7/WIlp7NDwhifAf7MCg/wjunSBLRo9h5hGED8ilcF1lOzoKztvWsl
uCTXqoeg7tYELJ6+QIuaW5jBJJaBeFwjXix8YicS8D2hu1SsdtECsiA1594lYfl9
kcm8Y30CAwEAAaN0MHIwHQYDVR0OBBYEFNfBWaK8PNdddcxVygky86zRy06nMB8G
A1UdIwQYMBaAFNfBWaK8PNdddcxVygky86zRy06nMA8GA1UdEwEB/wQFMAMBAf8w
HwYDVR0RBBgwFoIUZXhwaXJlZC5leGFtcGxlLnRlc3QwDQYJKoZIhvcNAQELBQAD
ggEBAAd0LerWdfQz9WMmMZ5oAghtLYAZC/pm3+h/PnPraqUAKtSD96bEc+SnB3dA
sNZNsBktvodv7GocY8OJqi8Xb1hdch5gkd8PX/S1u1ulMbPh/Sw3ThAcYF3JOYA3
RpW2clfZ2CTXPefpzOu5SqFcy10VOU6rBqcgBWVEPpYtnTlharpteuq9LCG8GPvu
rkcpO+1/P9DP1G7DnXXmrBSEgi5YLbSDXP4FXhswz9kzyVwAuUtkNVkbrMDoejHT
kYj82+OqoyEY3pj7FP9WOsTcOoZ1xtD9fGgr9EKmwIZBz1JUMMXxCYZJjHpLCwoS
LTE+eTMLFwDXEzwq7bLsu+PyECQ=
-----END CERTIFICATE-----
";

pub const EXPIRED_KEY: &str = "-----BEGIN PRIVATE KEY-----
MIIEvwIBADANBgkqhkiG9w0BAQEFAASCBKkwggSlAgEAAoIBAQDi+qny4eBiWQh7
3iclVJZMN9Kp93H7WKUqwwnAvVAVinwnC63zGg544gJsigy9azBxR/9E6xdcj3LX
pkX29AdI4vB2xsgqH0At/xom/kNCKdYp07UjTuvS8W26Gb+VJ4SSDegza8AeRyoa
O/mS3bc3exMUIh3vc3n7b8mwcs7c0jheIo9tO/5gmlWu10Tn4k6/IvTIBjKELF8C
fwWSYbF0mqvDO/1iJaezQ8IYnwH+zAoP8I7p0gS0aPYeYRhA/IpXBdZTs6Cs7b1r
Jbgk16qHoO7WBCyevkCLmluYwSSWgXhcI14sfGInEvA9obtUrHbRArIgNefeJWH5
fZHJvGN9AgMBAAECggEACHqtPR/PilUBomD47OXVTIkcU1GlXiqgVvHczCi2VGut
OicvSyDa0Ay/Yu8gTTYzI9Q49snigEhylZhGTlSs7f3eVk2UPjCXLPC1+SVv/UmD
UOIyBtzkpedzfiuGkuucQfmHhl482dS2P68kYmZqeQXdv1eL7z1M3gX9zpvnWuvk
e3uziTnRQdTT4WhtAXlECkQbQnQnz0qgg/dbVDstduhj4xrmrezwihIh4aSGWiME
VViYzrWsV1By0O9qJgFMf/zggtlDmlIiOXMiMgl8ddejoXqg6M2MZjDL4i5KKL0D
sDTyyBQm4PZ+r7hEhRormvJpjFE+IdJRe1j7FKJA6QKBgQD9Nbe3C+I+vMHFZVTU
WbeLqklBZrrx3ZMVtOKniYV4fyST6OBH91npwt2TTsX+YzR2ibSiXvvxirHopb2T
065iP/SCIJPW4iHvG01hs3nMDzoxpqdLd+cDwunK932EumgyoGJ0WhBOjEvgeEm/
89IkqkFCUeFn5jZwytYf8rywFQKBgQDlevOqdTuwJh/avRLTe92yUlhaDK8cNzEi
V9hoo4KrL8VtQan4uPi1Vmj1bqaxZzgPSm40Fax6oX1Rw5ZcDB49SWb3ovQIeD5u
E+RmUZzDzFR+zMieZPuNbjHgmRcLYBEtIztiv3oRB+CwwGhmTyKoZ6LTdUNUl/l4
rjNVVYNXyQKBgQDKmLF/B0Yl9neADnzaT1KZsE1ew+iuXyAxjQKRFGqzp99HbVwO
mO3bKOyK0ct/qDaw5aufAyrI77U7tWlDH2r2978WYySHGXYXT5wRoT3BtSlV0scm
jjBMBSd1G6LVkSSP5V4BRJKpln2bhANWT6sDZSpD+ynELSHAC7tZ4qlwpQKBgQCh
pgOAvoYmJiToO6nISYe4dmMAQ9ESKhq1W3X4970zAzqqJMgriXjAnDbhNGm9q70E
oGSS0fWmiJ0zfHgtLOgcOdmLdUE7uiAYAHEyVij8j7GxhGWJlg7Q6J+/23ctLyXK
SvgpLkI5Pvha6Z5g+zuprx82n3KnY0p7ZRKJ+OvFaQKBgQCI1KXIwPGbkb5AnSlx
ZZJMgOvt7UuEfr/435OTw00Pa1KiQViOh0DTeZHD7XBsoUb6Cy+P3QYEvrtEO7EA
IsTB/E2uo55I/A4WI+5CiBqf6MBwea/DAMTpm/0fphokrquc9+8cMf4gzxalX9x2
H/X1lE+acWEf1jsVwSRDTeIyrQ==
-----END PRIVATE KEY-----
";

#[cfg(target_os = "macos")]
fn temp_base() -> PathBuf {
    // macOS per-user temp paths exceed the 104-byte Unix socket sun_path limit.
    PathBuf::from("/tmp")
}

#[cfg(not(target_os = "macos"))]
fn temp_base() -> PathBuf {
    std::env::temp_dir()
}

pub fn temp_dir(tag: &str) -> PathBuf {
    let dir = temp_base().join(format!("platform-nginx-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

pub fn chmod(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("chmod");
}

pub fn generate_cert(key: &Path, cert: &Path, cn: &str, san: &str, days: u32) {
    let output = Command::new("openssl")
        .args(["req", "-x509", "-newkey", "rsa:2048", "-nodes"])
        .arg("-keyout")
        .arg(key)
        .arg("-out")
        .arg(cert)
        .arg("-days")
        .arg(days.to_string())
        .arg("-subj")
        .arg(format!("/CN={cn}"))
        .arg("-addext")
        .arg(format!("subjectAltName=DNS:{san}"))
        .output()
        .expect("run openssl to generate test certificate");
    assert!(
        output.status.success(),
        "openssl failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    chmod(key, 0o600);
}

pub fn write_expired_pair(dir: &Path) -> (PathBuf, PathBuf) {
    let cert = dir.join("expired-cert.pem");
    let key = dir.join("expired-key.pem");
    std::fs::write(&cert, EXPIRED_CERT).expect("write expired cert");
    std::fs::write(&key, EXPIRED_KEY).expect("write expired key");
    chmod(&key, 0o600);
    (cert, key)
}

pub fn write_script(path: &Path, body: &str) {
    std::fs::write(path, body).expect("write test script");
    chmod(path, 0o755);
}

pub fn shell_quote(path: &Path) -> String {
    let raw = path.to_string_lossy();
    format!("'{}'", raw.replace('\'', "'\\''"))
}
