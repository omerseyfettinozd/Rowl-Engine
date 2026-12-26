--!strict
-- Written by the engine: ROWL_BLESS=1 cargo test -p rowl-stage --test api
type Moment = "enter" | "line" | "choice" | "exit"
type Channel = "sound" | "music" | "ambience" | "voice" | "ui"
type Change = "set" | "add" | "sub" | "toggle" | "push" | "remove" | "set_key"
type Sound = {
    channel: Channel?,
    bed: string?,
    filter: string?,
    gain: number?,
    pitch: number?,
    delay: number?,
    seconds: number?,
    slot: number?,
    loop: boolean?,
}
type Stop = { seconds: number?, bed: string? }
type Event = { name: Moment, line: number, option: number?, id: string? }

declare rowl: {
    var_get: (name: string) -> any,
    var_set: (name: string, value: any) -> (),
    var_change: (name: string, how: Change, value: any?, key: string?) -> (),
    get: (object: string, field: string) -> any,
    set: (object: string, field: string, value: any, seconds: number?, easing: string?) -> (),
    play: (sound: string, more: Sound?) -> (),
    stop: (channel: Channel, more: Stop?) -> (),
    on: (moment: Moment, handler: (event: Event) -> ()) -> (),
    call: (name: string, ...any) -> any,
    scene: string,
}

declare function has(all: any, one: any): boolean
