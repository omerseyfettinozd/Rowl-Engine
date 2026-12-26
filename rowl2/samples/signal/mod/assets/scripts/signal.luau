-- Runs in every scene of the game, in a script engine of its own.
function on_enter()
    if rowl.scene == "İşaret" then
        -- `morse` is a function of the plugin, plugins/morse.wasm.
        -- The keeper signals in his own language, whatever the player reads.
        rowl.var_set("signal", rowl.call("morse", "Fener burada"))
    elseif rowl.scene == "Son: Cevap" then
        -- Stays from one new game to the next, which is why the mod asks for `persistent_vars`.
        rowl.var_set("signal_answered", true)
    end
end
