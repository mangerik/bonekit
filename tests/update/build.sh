# Sourced by what builds an editor for the tests of updates: it asks a server on this computer, and trusts its key.
BONEKIT_UPDATE_FROM=http://127.0.0.1:28617/update.txt
BONEKIT_UPDATE_RELEASES=http://127.0.0.1:28617/releases
BONEKIT_UPDATE_KEYS=$(node tests/update/server.mjs keys)
BONEKIT_UPDATE_TEAM=-
export BONEKIT_UPDATE_FROM BONEKIT_UPDATE_RELEASES BONEKIT_UPDATE_KEYS BONEKIT_UPDATE_TEAM
