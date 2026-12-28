#!/bin/sh
# nginx does not start when it should listen on IPv6 and the machine has none.
[ -e /proc/net/if_inet6 ] || sed -i '/listen \[::\]/d' /etc/nginx/conf.d/door.stream
