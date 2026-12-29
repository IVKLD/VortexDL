#!/bin/sh
case "$1" in
  *Username*|*username*) printf '%s\n' "$VORTEX_GIT_USERNAME" ;;
  *) printf '%s\n' "$VORTEX_GIT_PASSWORD" ;;
esac
