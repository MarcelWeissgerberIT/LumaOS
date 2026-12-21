# Projekt Atlas

Lege fest, wer für die Freigabe verantwortlich ist. Speichere den Namen und wähle den aktuellen Status. Mit **App erweitern** und dem Wunsch `Ergaenze eine Liste` kannst du in der Kopie auch die nächsten Schritte sammeln.

```lumascript
window "Projekt Atlas"
state owner: Text = "Mira"
state progress: Text = "In Arbeit"
field "Verantwortlich" owner
show "Status" progress
button "Bearbeiten" set progress "In Arbeit"
button "Freigeben" set progress "Freigegeben"
```
