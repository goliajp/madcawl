# the context is made by build.sh: rootfs/ holds the binary and the shared libraries it loads, nothing else
FROM scratch
COPY rootfs/ /
USER 65534:65534
ENTRYPOINT ["/madcawl-shell", "render"]
