# Project board

Enter an owner and a task, then press **Add**. Use **Done** to count completed tasks. LumaDB saves the fields, the list and the counter together.

```lumascript
window "Board"
database local
state owner: Text = ""
state draft: Text = ""
state tasks: List = []
state done: Int = 0

field "Owner" owner
field "Task" draft
list "Tasks" tasks
show "Done" done
button "Add" append tasks draft
button "Done" add done 1
```
