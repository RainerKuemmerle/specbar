# Command line contract

`specbar` takes no arguments in M0.

| Outcome | Status | Standard error |
|---|---|---|
| SIGTERM or SIGINT | 0 | nothing |
| No compositor to connect to | 1 | `specbar: cannot connect to the Wayland compositor: <cause>` |
| Connection lost, or protocol error | 1 | `specbar: lost the Wayland connection: <cause>` |
| Startup failure of the loop itself | 1 | `specbar: cannot set up the event loop: <cause>` |
| Any argument | 2 | `specbar: unexpected argument: <arg>` |

The compositor is found through `WAYLAND_SOCKET`, or `WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR`.
