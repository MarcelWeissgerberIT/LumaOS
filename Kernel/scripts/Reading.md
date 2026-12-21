# Reading desk

Enter a title, then choose **Add book**. Set a page count and use **Read** to update the total. The list and the counter share one window.

```lumascript
window "Reading desk"
state book: Text = ""
state books: List = []
state step: Int = 10
state pages: Int = 0

field "Book" book
list "Books" books
field "Pages per session" step
show "Pages read" pages
when pages >= 30 "Reading goal reached"
button "Add book" append books book
button "Read" add pages step
button "Undo" sub pages step
button "Clear total" set pages 0
```
