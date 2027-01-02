function on_enter()
  if rowl.scene == "@Template.Harbour.Pier" then
    rowl.set("@Template.Background", "sprite.tint", "#334466", 0.5)
    rowl.var_set("@Template.Harbour.Dark", true)
  end
end
