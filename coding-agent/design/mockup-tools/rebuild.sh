set -e
cd "$(dirname "$0")"
rm -rf mockup/project
mkdir -p mockup/project
cp canvas/*.dc.html mockup/project/
python3 -I patch_shell.py mockup/project/Shell.dc.html
python3 -I patch_casey.py mockup/project/CaseyScreen.dc.html
python3 -I patch_apps.py mockup/project/AppsScreen.dc.html
python3 -I patch_apply.py mockup/project/ApplyScreen.dc.html
python3 -I patch_ref.py mockup/project/RefScreen.dc.html
python3 -I patch_usage.py mockup/project/UsageScreen.dc.html
python3 -I patch_set.py mockup/project/SetScreen.dc.html
python3 -I patch_onboarding.py mockup/project/Onboarding.dc.html
python3 -I patch_wire.py mockup/project
python3 -I build_mockup.py
node wire_check.mjs mockup/project
