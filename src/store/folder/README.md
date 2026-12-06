# A Folder's Parts

What `../folder.rs` holds past a folder opened and read without following
a link, one file to a part, each a module of it:

- `closed.rs`: a folder other accounts may write in, closed by a folder
  of this account's alone. Each file this account writes there has a
  link in its own folder, and a file there is read, touched and written
  over only where it is the very file that link names.
