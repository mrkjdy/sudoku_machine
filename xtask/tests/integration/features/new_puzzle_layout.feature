Feature: Start a puzzle on a short screen

  @browser
  Scenario: Reach Start by touch in a short landscape viewport
    Given the New Puzzle screen is open
    When I resize the browser viewport to 844 by 210
    Then Start is clipped in the New Puzzle form
    When I swipe up in the New Puzzle form
    Then Start is fully visible in the New Puzzle form
    And Back is clipped in the New Puzzle form
    When I drag from Start in New Puzzle
    Then the New Puzzle screen is shown
    When I swipe up in the New Puzzle form
    Then Start is fully visible in the New Puzzle form
    And Start reaches the top of the New Puzzle form
    When I tap Start in New Puzzle
    Then the Game screen is shown

  @browser
  Scenario: Keyboard navigation reveals Start in a short viewport
    Given the New Puzzle screen is open
    When I resize the browser viewport to 844 by 210
    Then Start is clipped in the New Puzzle form
    When I press the key sequence "Arrow Down, Arrow Down, Arrow Down, Arrow Down"
    Then Start is fully visible in the New Puzzle form
    When I press the key sequence "Enter"
    Then the Game screen is shown

  @browser
  Scenario: Keep Seed editable as the software keyboard changes the visible height
    Given the game is open on Home
    When I resize the browser viewport to 844 by 390
    And I enable browser touch emulation
    And I choose New Puzzle
    Then the New Puzzle screen is shown
    When I tap Seed in New Puzzle
    Then the browser Seed field remains focused above the keyboard
    When I tap beside Seed
    Then the browser and game lose focus on Seed
    When I tap Seed in New Puzzle
    Then the browser and game keep focus on Seed
    When the simulated software keyboard leaves 105 vertical pixels visible at offset 16
    Then the game canvas is 105 pixels tall at offset 16
    And the browser Seed field remains focused above the keyboard
    When I swipe up in the New Puzzle form
    Then the browser and game keep focus on Seed
    When I type "short-"
    Then the seed field displays "short-"
    When the simulated software keyboard leaves 22 vertical pixels visible at offset 16
    Then the game canvas is 22 pixels tall at offset 16
    And the browser Seed field remains focused above the keyboard
    When I type "screen-seed"
    Then the seed field displays "short-screen-seed"
    When the simulated software keyboard closes
    Then the canvas fills the normal viewport
    And Start is fully visible in the New Puzzle form
    When I tap Start in New Puzzle
    Then the Game screen is shown
    And the seed "short-screen-seed" is displayed

  @browser
  Scenario: Use only the safe-area insets that overlap the keyboard viewport
    Given the game is opened on a phone viewport of 390 by 844
    When the simulated safe area has a 47-pixel top inset and a 34-pixel bottom inset
    Then the game canvas is 763 pixels tall at offset 47
    When I choose New Puzzle
    Then the New Puzzle screen is shown
    When I tap Seed in New Puzzle
    Then the browser Seed field remains focused above the keyboard
    When the simulated software keyboard leaves 22 vertical pixels visible at offset 32
    Then the game canvas is 7 pixels tall at offset 47
    When the simulated software keyboard leaves 22 vertical pixels visible at offset 60
    Then the game canvas is 22 pixels tall at offset 60
    When the simulated software keyboard leaves 22 vertical pixels visible at offset 798
    Then the game canvas is 12 pixels tall at offset 798
    When the simulated software keyboard closes
    Then the game canvas is 763 pixels tall at offset 47
