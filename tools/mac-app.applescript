-- Ludwig.app (tools/mac-app.sh): hands the drawing that was double-clicked to the program, which shows it in the browser.

on run
	set asked to display dialog "Open a drawing, or begin a new one." with title "Ludwig" buttons {"Cancel", "New", "Open"} default button "Open" cancel button "Cancel"
	if button returned of asked is "New" then
		set there to POSIX path of (choose file name with prompt "Where shall the new drawing be?" default name "Drawing.mies")
		if there does not end with ".mies" then set there to there & ".mies"
		try
			do shell script quoted form of (my inside("ludwig")) & " draft new " & quoted form of there
			my show(there)
		on error why
			my tell_(why)
		end try
	else
		my show(POSIX path of (choose file with prompt "Which drawing?" of type {"mies"}))
	end if
end run

on open these
	repeat with one in these
		my show(POSIX path of one)
	end repeat
end open

on inside(name)
	return (POSIX path of (path to me)) & "Contents/Resources/" & name
end inside

-- The program goes on by itself until its window has been closed for five minutes. What it says in its first second and a
-- half is why it could not begin.
on show(drawing)
	set begin to quoted form of (my inside("ludwig")) & " draft open " & quoted form of drawing & " --page " & quoted form of (my inside("page")) & " --show --idle 300"
	set watch to "said=$(mktemp); " & begin & " > /dev/null 2> \"$said\" < /dev/null & went=$!; n=0; while [ $n -lt 15 ]; do sleep 0.1; n=$((n+1)); if ! kill -0 $went 2> /dev/null; then wait $went && exit 0; cat \"$said\" >&2; exit 1; fi; done; rm -f \"$said\""
	try
		do shell script watch
	on error why
		my tell_(why)
	end try
end show

on tell_(why)
	display alert "Ludwig could not open the drawing." message why as critical
end tell_
