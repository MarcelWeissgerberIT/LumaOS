# Mein Lesetag

Heute möchte ich 30 Seiten lesen.

```lumascript
app "Mein Lesetag"
state seiten: Int = 0

show "Heute gelesene Seiten" seiten
when seiten >= 30 "Tagesziel erreicht!"

button "+10 Seiten" add seiten 10
button "-10 Seiten" sub seiten 10
button "Neuer Tag" set seiten 0
```
