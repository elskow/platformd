# platformd

platformd is a single-server application platform. Apps are declared in one local
`apps.yaml`; the daemon reconciles them onto systemd and Podman, sleeps idle web
apps, and wakes them on the first request.

## Stack

| Layer   | Technology                                                         |
| ------- | ------------------------------------------------------------------ |
| Core    | Rust                                                               |
| Runtime | systemd socket activation, systemd-socket-proxyd, Podman (quadlet) |
| Edge    | nginx                                                              |
| Console | React, TanStack Query, TanStack Router, Tailwind CSS, Vite         |
| Storage | Local JSON state and file-backed configuration                     |
