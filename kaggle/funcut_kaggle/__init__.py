#!/usr/bin/env python3
"""FUNCUT on Kaggle: the notebook's engine room.

The notebook cells stay small on purpose — three of them, install, studio,
demo — and everything with weight lives here: the install that survives a
session save, the MCP client that speaks to `concat --mcp headless`, the
two-T4 image forge, the GPU critic, and the Studio the browser opens.

Import what the cells import:

    from funcut_kaggle import bootstrap, studio, demo

Nothing here needs the window, and nothing here needs root.
"""

__version__ = "0.1.0"

from . import paths  # noqa: F401  (import order: paths is imported first everywhere)
