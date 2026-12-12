export type State = { gold: number, visits: number, inventory: { string } }

local M = {}
function M.on_enter(state: State)
    state.visits = "bir"                 -- 1: sayı alanına metin
    state.gld = state.gold + 1           -- 2: yazım hatası (gld)
    rowl.say(state.gold)                 -- 3: metin bekleyen API'ye sayı
    rowl.sya("selam")                    -- 4: olmayan API
    local n: number = state.inventory[1] -- 5: metin listesinden sayı
    return n
end
return M
