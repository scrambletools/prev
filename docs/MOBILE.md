# prev on phones and tablets

prev on iPhone, iPad and Android (`crates/prev-mobile`) aims to do what the desktop version does.
It hosts the same PDF, image and Markdown windows under a touch interface. What it leaves out, and why:

| Left out | Why |
| --- | --- |
| Tabs, several windows | One document shows at a time. Recent files go back to another at the page where it was left |
| Split View | A phone has no room for two documents |
| Control by agents (`prev --mcp`) | Apps on these systems can't start or reach one another that way |
| The assistant's tools for windows, panels, printing, exporting and files by path | There is one window, and a model knows no path here. The same things are in the menus |
| Default app settings, update checks, shortcuts | The system and the stores take care of these, or there is no keyboard |
| Edit in place beside a file, such as its folder's images | The system gives prev the one file that was opened |
| Showing a file in its folder, moving and renaming it | The system's file app does this |

On an iPad or a large tablet, tabs are worth adding: several documents are common there, and there is
room for the strip. Split View is less so, as both systems can put two apps side by side, but not prev
twice. Both would need prev-mobile to keep more than one document open.
