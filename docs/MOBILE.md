# prev on phones and tablets

prev on iPhones, iPads and Android phones and tablets (`crates/prev-mobile`) aims to do what the desktop version does.
It hosts the same PDF, image and Markdown windows under a touch interface. What it leaves out, and why:

| Left out | Why |
| --- | --- |
| Tabs, several windows | One document shows at a time. Recent files go back to another at the page where it was left |
| Split View | A phone has no room for two documents |
| Control by agents (`prev --mcp`) | Apps on these systems can't start or reach one another that way |
| The assistant's tools for windows, panels, printing, exporting and files by path | There is one window, and a model knows no path here. The same things are in the menus |
| Adding pictures to a Markdown document | prev gets a copy of the one file, so a picture beside it can't be found from it |
| Default app settings, update checks | The system and the stores take care of these |
| Changing the shortcuts, and the one for going to a page | There is no settings file to edit, and no field for a page's number |
| Edit in place beside a file, such as its folder's images | The system gives prev the one file that was opened |
| Showing a file in its folder, moving and renaming it | The system's file app does this |

## iPhone and Android

Both versions are the same program with the same features, and should behave the same on phones and
tablets. What differs comes from the systems:

| | iPhone and iPad | Android |
| --- | --- | --- |
| Going back | The arrow or check mark at the top | Also Android's Back, which closes what is open first |
| Saving an exported file | Goes to prev's folder in Files | Android asks where. Several pictures at once go to `Download/prev`; Android 9 asks where to put one archive |
| Saving a picture to the photo library | Save Image in the share sheet | Export it to a folder of pictures, as Android's share sheet has nothing to save it with |
| Recent files | Every file opened from Files or another app | Not those of an app that lets prev read its file only once |
| Saving to the file itself | Works for files opened from Files or another app | Mail and some other apps let prev only read a file, so prev offers to save a copy after the first edit |
| Accent color | Chosen in prev | Android's own, unless prev's settings turn that off |
| Enter on the keyboard while typing lines | Says return | Shows a check mark, and starts a line all the same, until scramble-ui can say otherwise |
| Sharing text from another app | Only files reach prev | Only files. prev is not offered for plain text files there, as Android can't tell them from words someone selected |
| A model server without HTTPS | Works on the home network | Left out on purpose: Android asks for HTTPS everywhere |
| Settings on a new phone | Come with an iCloud backup | Start anew |

## Computers that run Android

Googlebooks, Chromebooks and other computers that run Android have a keyboard, a mouse and windows. The
Android app asks Android which it is on when it starts (the feature `android.hardware.type.pc`), and on a
computer runs the interface of the macOS, Windows and Linux versions (`crates/prev/src/app.rs`), with its
tabs, Split View, menus, shortcuts, settings and drag and drop. Phones and tablets keep the touch
interface. What differs from the other desktops comes from Android:

| | On a computer that runs Android |
| --- | --- |
| Files | Android gives addresses, not paths. prev edits a copy and saves each change on to the file. Where Android refuses that, prev offers to save a copy, and keeps the tab until it is answered |
| Windows | Each further window is a process of its own, eight at most. Files that don't fit in a window of their own open as tabs |
| Merge All Windows | Not there, as a tab can't move between processes. Move Tab to New Window opens its file in the new one |
| Printing, sharing, exporting | Android's own dialogs |
| Settings | No default app, update check or storage places, and no control by agents, as on phones |
| The assistant's tools for printing, exporting and files by path | Left out, as on phones |

`packaging/android/desktop-test.sh` tries it in an emulator of such a computer, as a job of the workflow
"Android trial".

Tabs are worth adding on iPads and large tablets as well. Split View is less so there, as both systems
can put two apps side by side. Both need prev-mobile to keep more than one document open.
