# Browser, a ContextSprite plugin

Opens a public web page the way a browser asks for it and reads what it
says: its title and text, or its data if it is JSON. It follows where a
page sends you and carries the cookies set on the way. It does not run
a page's scripts, so a page that is built by them comes back empty.

It offers one tool, `open`, to the assistants and workflows the person
shares it with, and to other plugins whose manifest says they use it
(`"uses": ["browser"]`): those are for sites that have no service of
their own.

Its manifest asks for any website (`*:443`). The box gives that as public
https sites only: never the machine it runs on or the network around it.

    cargo test          # reading a page, following, cookies
    rustup target add wasm32-wasip2
    ./build.sh          # out/browser.wasm, out/browser.json

A plugin is a WebAssembly component plus a manifest. The box runs it in a
sandbox: it reaches only the servers its manifest names, through the box.
The interface it is built against is in `wit/host.wit`, copied from
[contextsprite/hub](https://github.com/contextsprite/hub).

A tag `vX.Y.Z` matching the manifest's version makes a release with both
files and their checksums. A box installs the release the hub's index pins.
