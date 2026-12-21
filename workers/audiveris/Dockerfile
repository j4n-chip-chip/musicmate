# Audiveris scanner worker (T2.3). Audiveris is AGPL-3.0: it runs unchanged
# in this separate container and is never linked into MusicMate's code.
FROM ubuntu:24.04
ARG AUDIVERIS_VERSION=5.11.0
# The package is unpacked rather than installed: its desktop-menu setup
# script fails in a container. Its libraries are installed by hand instead
# (its own list, plus GTK, which it loads even without a screen).
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl python3 \
    libasound2t64 libbsd0 libmd0 libx11-6 libxau6 libxcb1 libxdmcp6 libxext6 libxi6 \
    libxrender1 libxtst6 zlib1g libgtk-3-0t64 \
 && curl -fsSL -o /tmp/audiveris.deb \
    "https://github.com/Audiveris/audiveris/releases/download/${AUDIVERIS_VERSION}/Audiveris-${AUDIVERIS_VERSION}-ubuntu24.04-x86_64.deb" \
 && dpkg-deb -x /tmp/audiveris.deb / \
 && rm -rf /tmp/audiveris.deb /var/lib/apt/lists/*
COPY server.py /srv/server.py
# Audiveris keeps its settings and logs in HOME; nobody has no home of its own.
ENV AUDIVERIS=/opt/audiveris/bin/Audiveris PORT=8000 HOME=/tmp
EXPOSE 8000
USER nobody
CMD ["python3", "/srv/server.py"]
