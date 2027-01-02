function on_enter()
  rowl.var_change("@Template.Jar.Money", "add", 2)
  if rowl.var_get("@Template.Jar.Money") >= 10 then
    rowl.var_set("@Template.Jar.State", "@Template.Jar.Full")
  end
end
