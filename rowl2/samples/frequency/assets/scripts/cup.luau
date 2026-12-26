-- A cup that fell is not on the desk any more, whatever scene comes next.
function on_enter()
  if not rowl.var_get("kept_cup") then
    rowl.set("Fincan", "sprite.opacity", 0)
  end
end
