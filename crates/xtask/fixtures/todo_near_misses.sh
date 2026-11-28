#!/usr/bin/env bash
echo "# TODO"
echo '
# FIXME
'
echo \# FIXME
echo example#FIXME
echo ${value#FIXME}
echo "$(echo "# TODO")"
echo $(echo sample)#FIXME
echo "$(case sample in sample) echo "# FIXME";; esac)"
echo "$((1 << bit)) # TODO"
(( mask = 1 << (bit + 1) ))
cat <<TEXT
# TODO
TEXT
cat <<"TEXT"
# TODO
TEXT
cat <<-'TEXT'
	# FIXME
	TEXT
cat <<< "# FIXME"
# TODO(fisher-a2q.1): Fill in the example.
