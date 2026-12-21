# My desk

Choose a label for your desk. The buttons update only this app.

```lumascript
app "My desk"
state presence: Text = "Available"
show "Current status" presence
when presence == "Deep work" "Back at noon"

button "Focus" set presence "Deep work"
button "Break" set presence "On a break"
button "Ready" set presence "Available"
```
