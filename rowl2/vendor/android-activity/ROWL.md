# android-activity 0.6.2

From https://crates.io/crates/android-activity/0.6.2 (MIT or Apache-2.0), without the parts for
`GameActivity`, which Rowl does not use.

One change, in `src/native_activity/mod.rs`: motions of a stick or a cross go back to Android as not
handled. `winit` takes them for touches, and then Android does not make arrow keys of them, so a
game controller could press buttons but not choose any. Can go when `winit` leaves them alone.
