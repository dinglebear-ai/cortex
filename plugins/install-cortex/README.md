# install-cortex

This plugin helps you install Cortex and connects your AI app to it. It has the `install-cortex` skill, and the connection to your Cortex server in `.mcp.json`.

The skill walks you through setting up a server, a machine that only asks questions, or a machine that sends its logs. It uses the normal installer and `cortex setup start`, and then checks that you can sign in. Nothing is collected unless you choose it, and you see what is missing. For more settings there are `--set` and `--secret-file`, and `cortex setup effective --json` shows the settings in use with secrets hidden.

For skills that look into problems, use the `cortex` plugin. Neither plugin runs anything on its own when your AI app starts.
