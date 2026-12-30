# SSH server with its own Docker daemon and Podman for the VYRON test rig. Test use only.
# Nothing in here can see the containers of the computer that runs the tests.
FROM alpine:3 AS base

FROM registry:3 AS registry

FROM docker:29-dind
LABEL vyron-test=1

RUN apk add --no-cache openssh-server openssh-sftp-server openssh-keygen sudo podman nftables \
 && printf '[storage]\ndriver = "vfs"\n' > /etc/containers/storage.conf

# vyron and deploy as in the other images; vyron may use Docker directly, deploy needs sudo.
RUN adduser -D -s /bin/ash vyron  && echo 'vyron:vyron-test-pw'   | chpasswd \
 && adduser -D -s /bin/ash deploy && echo 'deploy:deploy-test-pw' | chpasswd \
 && (getent group docker || addgroup -S docker) \
 && addgroup vyron docker && addgroup vyron wheel \
 && echo '%wheel ALL=(ALL) ALL' > /etc/sudoers.d/wheel \
 && echo 'deploy ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/deploy \
 && chmod 0440 /etc/sudoers.d/wheel /etc/sudoers.d/deploy

RUN printf '%s\n' \
      'PasswordAuthentication yes' \
      'PermitRootLogin no' \
      'AllowTcpForwarding yes' \
      'MaxSessions 128' \
      'MaxStartups 200:30:400' \
      'PerSourcePenalties no' \
      'Subsystem sftp internal-sftp' \
      > /etc/ssh/sshd_config

# An image and a registry for the inner daemon, so that no test needs the internet.
COPY --from=base / /rig/base/
RUN tar -C /rig/base -cf /rig/base.tar . && rm -rf /rig/base
COPY --from=registry /bin/registry /usr/local/bin/registry
RUN printf '%s\n' 'version: 0.1' 'storage: { filesystem: { rootdirectory: /rig/registry } }' \
      'http: { addr: "127.0.0.1:5000" }' > /rig/registry.yml

COPY entrypoint.sh /usr/local/bin/rig-entrypoint
RUN chmod +x /usr/local/bin/rig-entrypoint

EXPOSE 22
ENTRYPOINT ["/usr/local/bin/rig-entrypoint"]
