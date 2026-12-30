ids=$(engine ps -a -q --no-trunc) || exit
[ -n "$ids" ] || exit 0
# Podman has another name for one field.
if command -v engine_is_podman >/dev/null; then id=.ID; else id=.Id; fi
engine container inspect --format '{"Id":{{json '$id'}},"Name":{{json .Name}},"Created":{{json .Created}},"State":{{json .State}},"Image":{{json .Image}},"RestartCount":{{json .RestartCount}},"Mounts":{{json .Mounts}},"Ports":{{json .NetworkSettings.Ports}},"Networks":{{json .NetworkSettings.Networks}},"ImageName":{{json .Config.Image}},"Labels":{{json .Config.Labels}},"RestartPolicy":{{json .HostConfig.RestartPolicy}},"Memory":{{json .HostConfig.Memory}},"NanoCpus":{{json .HostConfig.NanoCpus}}}' $ids
# A container that has gone in the meantime is no error; the others are listed.
status=$?
[ "$status" = 0 ] || engine container inspect --format '{{json .State.Status}}' $ids 2>/dev/null | grep -q . || exit "$status"
