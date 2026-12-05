export type State = { gold: number, visits: number, inventory: { string } }

local M = {}
function M.on_enter(state: State)
    state.visits = state.visits + 1
    rowl.say(`ziyaret: {state.visits}`)
end
return M
