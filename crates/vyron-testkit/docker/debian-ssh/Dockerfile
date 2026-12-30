# Debian SSH server for the VYRON test rig. Test use only: fixed, public passwords.
FROM debian:13-slim
LABEL vyron-test=1

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      openssh-server sudo git procps psmisc iproute2 iputils-ping \
      tar gzip zip unzip rsync curl ca-certificates file \
      less nano vim-tiny htop tmux screen ripgrep cron putty-tools docker-cli \
 && rm -rf /var/lib/apt/lists/* \
 && mkdir -p /run/sshd

# Users (see docs/guides/TEST_RIG.md):
#   vyron  - password login, sudo asks for the password, has a tool that is on PATH only in interactive shells
#   deploy - password login, passwordless sudo
#   plain  - password login, no sudo
RUN useradd -m -s /bin/bash vyron  && echo 'vyron:vyron-test-pw'   | chpasswd && usermod -aG sudo vyron \
 && useradd -m -s /bin/bash deploy && echo 'deploy:deploy-test-pw' | chpasswd \
 && useradd -m -s /bin/bash plain  && echo 'plain:plain-test-pw'   | chpasswd \
 && echo 'deploy ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/deploy && chmod 0440 /etc/sudoers.d/deploy

# A version-manager-style tool: its folder is added to PATH at the END of .bashrc,
# after the "return unless interactive" guard, exactly like popular version managers do.
RUN mkdir -p /home/vyron/.fakevm/bin \
 && printf '#!/bin/sh\necho "vmtool 1.2.3"\n' > /home/vyron/.fakevm/bin/vmtool \
 && chmod +x /home/vyron/.fakevm/bin/vmtool \
 && printf '\n# fake version manager\nexport PATH="$HOME/.fakevm/bin:$PATH"\n' >> /home/vyron/.bashrc \
 && chown -R vyron:vyron /home/vyron/.fakevm /home/vyron/.bashrc

COPY sshd-vyron-test.conf /etc/ssh/sshd_config.d/vyron-test.conf
COPY entrypoint.sh /usr/local/bin/rig-entrypoint
RUN chmod +x /usr/local/bin/rig-entrypoint

EXPOSE 22
ENTRYPOINT ["/usr/local/bin/rig-entrypoint"]
