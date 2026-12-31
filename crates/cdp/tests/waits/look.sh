ours=$(ps -axww -o pid=,ppid=,pgid=,stat=,etime=,command= | awk -v test="$PPID" '
  { line[NR] = $0; group[NR] = $3 }
  $1 == $3 && $2 == test { started[$3] }
  END { for (n = 1; n <= NR; n++) if (group[n] in started) print line[n] }')
if [ -z "$ours" ]; then
  echo "This test has no Chrome that runs."
  exit
fi
echo "The Chromes of this test, each process with its state and its age:"
echo "$ours" | awk '{ print $1, $4, $5, match($0, / --type=[^ ]*/) ? substr($0, RSTART + 1, RLENGTH - 1) : "the browser" }'
[ "$(uname)" = Darwin ] || exit 0
echo "$ours" | awk '$1 == $3 { print $1 }' | while read -r browser; do
  echo "Where the threads of the browser $browser are, its main thread first:"
  threads=$(perl -e 'alarm 30; exec @ARGV' sample "$browser" 1 -mayDie -file /dev/stdout) || echo "sample gave no answer in 30 s"
  echo "$threads" | awk '
    /^ +[0-9]+ Thread_/ { left = ++threads == 1 ? 40 : 0 }
    /^Sort by top of stack/ { left = 40 }
    /^Binary Images:/ { left = 0 }
    left-- > 0'
done
