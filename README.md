# Quickfiles
This is a personal project to get my hands dirty with [gpui](https://www.gpui.rs/).

The goal is to have a simple file manager that's easy to navigate with vim-like keybindings (similar to TUIs like `lf` or `ranger`).

Wishlist and goals:
- [ ] Three-pane layout (ranger-like)
- [ ] Moving within folders (`hjkl`, `gg`, `G`, `<ctrl>-d/<ctrl>-u`, `<ctrl>-o/<ctrl>-i`)
- [ ] Open files (`<enter>`)
- [ ] Show file/folder info (in the bottom info bar)
- [ ] Sidebar with list of devices (use special marks or `gd` to focus and `j/k <enter>` to move and open)
- [ ] Add session and global marks (`m[letter]`) and go to marks with `'[letter]`.
- [ ] Filter files (`/`)
- [ ] Create folders (`A`)
- [ ] Move, copy, rename and delete (`d/p`, `y/p`, `r`, `<del>`)
- [ ] Select files (`<space>`)
- [ ] Search for files (`g/`)
- [ ] Multiple tabs (`gt`, `gT`)
- [ ] "Open with..." (`<alt><enter>`)
- [ ] File previews
- [ ] Drag and drop
- [ ] Bulk rename
- [ ] Other layout options
- [ ] Theming (colors)


## State planning
This is just a temporary section to help me organize the state
of the application. Here it is how I thought of setting it up:

APPLICATION
    - tabs
    - user_preferences
    - shortcuts
    - activities

TAB
    - current_path
    - current_position
    - path_position_history (nice to have)
    - selected files
    - filter
    - search and related options
