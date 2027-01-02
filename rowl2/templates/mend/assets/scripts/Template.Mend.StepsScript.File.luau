function on_enter()
  local i = 0
  while i < 5 do
    rowl.var_change("@Template.Mend.Count", "add", 1)
  end
end
