# prev on phones and tablets

prev on iPhone, iPad and Android (`crates/prev-mobile`) aims to do what the desktop version does.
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

## Computers that run Android

Android laptops, such as Googlebooks, are desktop targets for the Android app too, so it has to work
there with a keyboard, a mouse and windows of any size. Still to do, after the first test builds:

- test with a keyboard and mouse, in a window that is resized, in the emulator's desktop windowing
- a mouse, and the keys held with others: the desktop's shortcuts and zooming with Ctrl and the wheel
  work in prev-mobile, but winit on Android passes on neither modifiers, nor the wheel, nor a mouse as
  one. On an iPad only Cut, Copy, Paste and Select all arrive. That is for the shared kit to add
- tabs and several windows
- Split View

Tabs are worth adding on iPads and large tablets as well. Split View is less so there, as both systems
can put two apps side by side. All of these need prev-mobile to keep more than one document open.
