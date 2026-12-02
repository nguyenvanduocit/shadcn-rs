// Both references use primary for bold menus. The Vue picker also changes
// the sidebar, while React keeps the base theme's sidebar variables.
export function applyBoldMenu(vars, source) {
  vars.accent = vars.primary
  vars["accent-foreground"] = vars["primary-foreground"]
  if (source === "vue") {
    vars["sidebar-accent"] = vars.primary
    vars["sidebar-accent-foreground"] = vars["primary-foreground"]
  }
}
